//! Developer CLI to smoke-test `cit-core` and `cit-ai` without the GUI.
//!
//! Examples:
//!   cit-cli login --student-id 999999999 --password ****
//!   cit-cli sync
//!   cit-cli status
//!   cit-cli dump --section timetable
//!   cit-cli ask "متى أقرب امتحان؟" --ai-base-url https://.../v1 --ai-model ... --ai-api-key ...
//!   cit-cli logout
//!   cit-cli forget

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use cit_ai::events::AiEvent;
use cit_ai::settings::ToolMode;
use cit_ai::tools::{SyncToolOutcome, ToolBackend};
use cit_ai::{AssistantService, RunRequest};
use cit_core::client::DEFAULT_BASE_URL;
use cit_core::models::Section;
use cit_core::secrets::{MemorySecretStore, SecretStore, WindowsSecretStore};
use cit_core::service::CachedData;
use cit_core::store::Store;
use cit_core::sync::{SectionOutcome, SyncEvent, SyncReport};
use cit_core::{service, CitService};
use clap::{Parser, Subcommand};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

#[derive(Parser, Debug)]
#[command(name = "cit-cli", version, about = "CIT Student App developer CLI")]
struct Cli {
    /// Directory holding the SQLite database (defaults to %LOCALAPPDATA%\cit-student-app)
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,

    /// Use the real portal (default: https://erp.cit.edu.ly)
    #[arg(long, global = true)]
    base_url: Option<String>,

    /// Keep secrets in memory only (for testing against a mock server)
    #[arg(long, global = true)]
    memory_secrets: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Log in and sync every section
    Login {
        #[arg(long)]
        student_id: String,
        /// Password (or set CIT_PASSWORD env var)
        #[arg(long, env = "CIT_PASSWORD", hide_env_values = true)]
        password: String,
    },
    /// Sync the last used account
    Sync,
    /// Show what is cached locally
    Status,
    /// Dump cached data as JSON (all or one section)
    Dump {
        #[arg(long)]
        section: Option<String>,
        /// Pretty print JSON
        #[arg(long)]
        pretty: bool,
    },
    /// Ask the AI assistant a question (streams the answer to stdout)
    Ask {
        /// The question / prompt
        prompt: String,
        /// Continue an existing conversation id
        #[arg(long)]
        conversation: Option<String>,
        /// Provider base URL (saved to settings)
        #[arg(long)]
        ai_base_url: Option<String>,
        /// Model name (saved to settings)
        #[arg(long)]
        ai_model: Option<String>,
        /// Provider API key (or set CIT_AI_API_KEY env var); saved to the secret store
        #[arg(long, env = "CIT_AI_API_KEY", hide_env_values = true)]
        ai_api_key: Option<String>,
        /// Tool mode: auto | on | off
        #[arg(long)]
        tools: Option<String>,
        /// Disable personal-data redaction (saved to settings)
        #[arg(long)]
        no_redact: bool,
        /// Let the assistant read contact messages (saved to settings)
        #[arg(long)]
        include_contact: bool,
    },
    /// Show or change saved assistant settings
    AiConfig {
        #[arg(long)]
        ai_base_url: Option<String>,
        #[arg(long)]
        ai_model: Option<String>,
        #[arg(long, env = "CIT_AI_API_KEY", hide_env_values = true)]
        ai_api_key: Option<String>,
        #[arg(long)]
        tools: Option<String>,
    },
    /// Sign out on the portal and drop the local session
    Logout,
    /// Delete an account and all its cached data + secrets
    Forget {
        #[arg(long)]
        account_id: Option<String>,
    },
    /// List remembered accounts
    Accounts,
}

struct App {
    service: Arc<CitService>,
    store: Arc<Store>,
    secrets: Arc<dyn SecretStore>,
}

fn data_dir(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = explicit {
        return dir;
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("cit-student-app");
    }
    PathBuf::from(".cit-data")
}

fn build_app(cli: &Cli) -> Result<App> {
    let dir = data_dir(cli.data_dir.clone());
    let db_path = dir.join("cit.db");
    let store =
        Arc::new(Store::open(&db_path).with_context(|| format!("open {}", db_path.display()))?);
    let secrets: Arc<dyn SecretStore> = if cli.memory_secrets {
        Arc::new(MemorySecretStore::new())
    } else {
        Arc::new(WindowsSecretStore)
    };
    let base_url = cli
        .base_url
        .clone()
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
    let service = Arc::new(CitService::with_options(
        store.clone(),
        secrets.clone(),
        base_url,
        Duration::from_millis(300),
    ));
    Ok(App {
        service,
        store,
        secrets,
    })
}

fn print_progress(event: SyncEvent) {
    match event {
        SyncEvent::SectionStarted { section } => {
            println!("… جاري جلب {section}");
        }
        SyncEvent::SectionFinished { section, outcome } => {
            let detail = match &outcome {
                SectionOutcome::Fresh { changed, .. } => {
                    if *changed {
                        "تم التحديث".to_string()
                    } else {
                        "محدّث مسبقاً".to_string()
                    }
                }
                SectionOutcome::Blocked { message } => format!("محجوب: {message}"),
                SectionOutcome::Unavailable { message } => format!("غير متاح: {message}"),
                SectionOutcome::Failed { code, message } => format!("فشل [{code}]: {message}"),
            };
            println!("  ✓ {section}: {detail}");
        }
        SyncEvent::Reauthenticated => println!("… انتهت الجلسة، تم تسجيل الدخول مجدداً"),
        SyncEvent::Finished { .. } => {}
    }
}

fn print_report(report: &SyncReport) {
    println!("الحساب: {}", report.account_id);
    for r in &report.results {
        let label = service::outcome_label(&r.outcome);
        let extra = match &r.outcome {
            SectionOutcome::Failed { message, .. } => format!(" — {message}"),
            SectionOutcome::Blocked { message } => format!(" — {message}"),
            SectionOutcome::Unavailable { message } => format!(" — {message}"),
            _ => String::new(),
        };
        println!("  {:<10} {}{}", r.section, label, extra);
    }
    if report.reauthenticated {
        println!("  (أعيد تسجيل الدخول تلقائياً)");
    }
    match &report.error {
        Some(e) => println!("النتيجة: خطأ [{}] {}", e.code, e.message),
        None => println!("النتيجة: اكتملت المزامنة"),
    }
}

/// CLI adapter between the AI tool engine and the portal cache.
struct CliBackend {
    service: Arc<CitService>,
}

fn report_to_outcome(report: &SyncReport) -> SyncToolOutcome {
    let mut fresh = Vec::new();
    let mut failed = Vec::new();
    let mut blocked = Vec::new();
    for r in &report.results {
        match &r.outcome {
            SectionOutcome::Fresh { .. } => fresh.push(r.section.clone()),
            SectionOutcome::Failed { .. } => failed.push(r.section.clone()),
            SectionOutcome::Blocked { .. } | SectionOutcome::Unavailable { .. } => {
                blocked.push(r.section.clone())
            }
        }
    }
    let ok = report.error.is_none() && failed.is_empty();
    let message = match (&report.error, failed.is_empty()) {
        (Some(err), _) => format!("تعذر تحديث البيانات: {}", err.message),
        (None, false) => format!("تم التحديث جزئياً: فشل {} قسم.", failed.len()),
        (None, true) => format!("تم تحديث البيانات ({} قسم).", fresh.len()),
    };
    SyncToolOutcome {
        ok,
        message,
        fresh_sections: fresh,
        failed_sections: failed,
        blocked_sections: blocked,
        error: report.error.as_ref().map(|e| e.code.clone()),
    }
}

#[async_trait]
impl ToolBackend for CliBackend {
    async fn cached_data(&self) -> Result<CachedData, String> {
        let state = self
            .service
            .startup_state()
            .map_err(|e| format!("تعذر قراءة البيانات المحفوظة: {e}"))?;
        let Some(account_id) = state.account_id else {
            return Err("لا يوجد حساب محفوظ. سجّل الدخول أولاً.".into());
        };
        self.service
            .cached_data(&account_id)
            .map_err(|e| format!("تعذر قراءة البيانات المحفوظة: {e}"))
    }

    async fn sync_now(&self) -> SyncToolOutcome {
        match self.service.sync_last(None).await {
            Ok(Some(report)) => report_to_outcome(&report),
            Ok(None) => SyncToolOutcome {
                ok: false,
                message: "لا يوجد حساب محفوظ.".into(),
                error: Some("no_account".into()),
                ..Default::default()
            },
            Err(e) => SyncToolOutcome {
                ok: false,
                message: format!("تعذر تحديث البيانات: {e}"),
                error: Some(e.code().to_string()),
                ..Default::default()
            },
        }
    }

    fn navigate(&self, screen: &str, params: Value) -> Result<(), String> {
        eprintln!("\n[تنقل] الشاشة: {screen} | المعاملات: {params}");
        Ok(())
    }
}

fn parse_tool_mode(raw: &str) -> Result<ToolMode> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "auto" => Ok(ToolMode::Auto),
        "on" => Ok(ToolMode::On),
        "off" => Ok(ToolMode::Off),
        other => bail!("قيمة --tools غير صالحة: {other} (المسموح: auto | on | off)"),
    }
}

fn apply_ai_flags(
    assistant: &AssistantService,
    ai_base_url: &Option<String>,
    ai_model: &Option<String>,
    ai_api_key: &Option<String>,
    tools: &Option<String>,
    no_redact: bool,
    include_contact: bool,
) -> Result<()> {
    let mut settings = assistant.settings();
    let mut changed = false;
    if let Some(url) = ai_base_url {
        settings.base_url = url.clone();
        changed = true;
    }
    if let Some(model) = ai_model {
        settings.model = model.clone();
        changed = true;
    }
    if let Some(tools) = tools {
        settings.tool_mode = parse_tool_mode(tools)?;
        changed = true;
    }
    if no_redact {
        settings.redact_personal = false;
        changed = true;
    }
    if include_contact {
        settings.include_contact = true;
        changed = true;
    }
    if changed {
        assistant.save_settings(&settings)?;
    }
    if let Some(key) = ai_api_key {
        assistant.save_api_key(&settings.provider_id, key)?;
    }
    Ok(())
}

fn print_ai_config(assistant: &AssistantService) -> Result<()> {
    let s = assistant.settings();
    let has_key = assistant.has_api_key(&s.provider_id)?;
    println!(
        "المزوّد: {} ({})",
        s.provider_id,
        if has_key {
            "المفتاح محفوظ"
        } else {
            "لا يوجد مفتاح"
        }
    );
    println!(
        "Base URL: {}",
        if s.base_url.is_empty() {
            "—"
        } else {
            &s.base_url
        }
    );
    println!(
        "الموديل: {}",
        if s.model.is_empty() { "—" } else { &s.model }
    );
    println!(
        "وضع الأدوات: {:?} | دعم الأدوات: {:?}",
        s.tool_mode, s.supports_tools
    );
    println!(
        "إخفاء البيانات الشخصية: {} | رسائل التواصل: {}",
        if s.redact_personal {
            "مفعّل"
        } else {
            "معطّل"
        },
        if s.include_contact {
            "مفعّلة"
        } else {
            "معطّلة"
        }
    );
    if !s.models.is_empty() {
        println!("موديلات محفوظة: {}", s.models.len());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn cmd_ask(
    app: &App,
    prompt: &str,
    conversation: Option<String>,
    ai_base_url: &Option<String>,
    ai_model: &Option<String>,
    ai_api_key: &Option<String>,
    tools: &Option<String>,
    no_redact: bool,
    include_contact: bool,
) -> Result<()> {
    let assistant = AssistantService::new(app.store.clone(), app.secrets.clone());
    apply_ai_flags(
        &assistant,
        ai_base_url,
        ai_model,
        ai_api_key,
        tools,
        no_redact,
        include_contact,
    )?;
    let settings = assistant.settings();
    let mut missing = Vec::new();
    if settings.base_url.trim().is_empty() {
        missing.push("--ai-base-url");
    }
    if settings.model.trim().is_empty() {
        missing.push("--ai-model");
    }
    if !assistant.has_api_key(&settings.provider_id)? {
        missing.push("--ai-api-key (أو CIT_AI_API_KEY)");
    }
    if !missing.is_empty() {
        bail!(
            "إعدادات المساعد غير مكتملة، ينقص: {}. مرّرها مرة واحدة لحفظها.",
            missing.join("، ")
        );
    }

    let account_id = app
        .service
        .startup_state()?
        .account_id
        .context("لا يوجد حساب محفوظ. استخدم: cit-cli login")?;

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let cancel = CancellationToken::new();
    let cancel_ctrlc = cancel.clone();
    let ctrlc_task = tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            cancel_ctrlc.cancel();
        }
    });

    let backend: Arc<dyn ToolBackend> = Arc::new(CliBackend {
        service: app.service.clone(),
    });
    let assistant = Arc::new(assistant);
    let text = prompt.to_string();
    let runner = {
        let assistant = assistant.clone();
        let backend = backend.clone();
        let cancel = cancel.clone();
        tokio::spawn(async move {
            assistant
                .run_turn(RunRequest {
                    account_id,
                    conversation_id: conversation,
                    text,
                    backend,
                    tx,
                    cancel,
                })
                .await;
        })
    };

    let mut stdout = std::io::stdout();
    let mut printed_any = false;
    while let Some(ev) = rx.recv().await {
        match ev {
            AiEvent::ConversationCreated {
                conversation_id,
                title,
            } => {
                eprintln!("[محادثة جديدة: {title} | {conversation_id}]");
            }
            AiEvent::TextDelta { delta } => {
                print!("{delta}");
                let _ = stdout.flush();
                printed_any = true;
            }
            AiEvent::ToolCallStarted { label, .. } => {
                eprintln!("\n  ⚙ {label}…");
            }
            AiEvent::ToolCallFinished { ok, summary, .. } => {
                eprintln!("  {} {summary}", if ok { "✓" } else { "✗" });
            }
            AiEvent::Done {
                conversation_id,
                tool_rounds,
                fallback,
                ..
            } => {
                if printed_any {
                    println!();
                }
                eprintln!(
                    "[اكتمل | المحادثة: {conversation_id} | جولات الأدوات: {tool_rounds}{}]",
                    if fallback {
                        " | وضع البيانات المختصرة"
                    } else {
                        ""
                    }
                );
                break;
            }
            AiEvent::Cancelled { partial, .. } => {
                if !partial.is_empty() && !printed_any {
                    print!("{partial}");
                }
                eprintln!("\n[تم إلغاء التوليد]");
                break;
            }
            AiEvent::Error { code, message } => {
                eprintln!("\nخطأ [{code}]: {message}");
                break;
            }
        }
    }
    let _ = runner.await;
    ctrlc_task.abort();
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();
    let app = build_app(&cli)?;
    let service = &app.service;

    match &cli.command {
        Command::Login {
            student_id,
            password,
        } => {
            let progress = |ev: SyncEvent| print_progress(ev);
            let report = service
                .sign_in(student_id, password, Some(&progress))
                .await
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            print_report(&report);
        }
        Command::Sync => {
            let progress = |ev: SyncEvent| print_progress(ev);
            match service.sync_last(Some(&progress)).await? {
                Some(report) => print_report(&report),
                None => println!("لا يوجد حساب محفوظ. استخدم: cit-cli login"),
            }
        }
        Command::Status => {
            let state = service.startup_state()?;
            let Some(account_id) = state.account_id else {
                println!("لا يوجد حساب محفوظ.");
                return Ok(());
            };
            let cached = state.cached.unwrap_or_default();
            let account = cached.account.clone();
            println!(
                "الحساب: {} ({})",
                account
                    .as_ref()
                    .map(|a| a.display_name.as_str())
                    .unwrap_or("-"),
                account_id
            );
            if let Some(acc) = &account {
                println!(
                    "الطالب: {} | القسم: {} | الفصل: {}",
                    acc.student_id,
                    acc.department.as_deref().unwrap_or("-"),
                    acc.term.as_deref().unwrap_or("-")
                );
            }
            match cached.last_synced_at {
                Some(ts) => println!(
                    "آخر مزامنة: {}",
                    chrono::DateTime::from_timestamp(ts, 0)
                        .map(|d| d
                            .with_timezone(&chrono::Local)
                            .format("%Y-%m-%d %H:%M")
                            .to_string())
                        .unwrap_or_else(|| ts.to_string())
                ),
                None => println!("آخر مزامنة: لا يوجد"),
            }
            for section in Section::ALL {
                let status = cached
                    .status_for(section)
                    .map(|s| s.status.as_str())
                    .unwrap_or("—");
                let fetched = cached
                    .fetched_at(section)
                    .map(|t| t.to_string())
                    .unwrap_or_else(|| "—".into());
                let has = cached.fetched_at(section).is_some();
                println!(
                    "  {:<10} الحالة: {:<11} متوفر: {:<5} آخر جلب: {}",
                    section.key(),
                    status,
                    if has { "نعم" } else { "لا" },
                    fetched
                );
            }
            if let Some(d) = &cached.dashboard {
                if let Some(m) = &d.metrics_typed.absence_percent {
                    println!("نسبة الغياب: {m}%");
                }
            }
            if let Some(c) = &cached.courses {
                println!(
                    "المقررات: {} | المحاضرات: {}",
                    c.courses.len(),
                    c.courses.iter().map(|x| x.lectures.len()).sum::<usize>()
                );
            }
            if let Some(e) = &cached.exams {
                println!("الامتحانات: {}", e.exams.len());
            }
        }
        Command::Dump { section, pretty } => {
            let state = service.startup_state()?;
            let Some(account_id) = state.account_id else {
                println!("لا يوجد حساب محفوظ.");
                return Ok(());
            };
            let cached = service.cached_data(&account_id)?;
            let value = match section.as_deref() {
                None => serde_json::to_value(&cached)?,
                Some("account") => serde_json::to_value(&cached.account)?,
                Some("statuses") => serde_json::to_value(&cached.statuses)?,
                Some("snapshots") => serde_json::to_value(&cached.snapshots)?,
                Some(key) => {
                    let sec =
                        Section::from_key(key).with_context(|| format!("قسم غير معروف: {key}"))?;
                    let raw = service.store.get_snapshot(&account_id, sec.key())?;
                    match raw {
                        Some(rec) => serde_json::from_str::<serde_json::Value>(&rec.payload_json)?,
                        None => serde_json::Value::Null,
                    }
                }
            };
            if *pretty {
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("{}", serde_json::to_string(&value)?);
            }
        }
        Command::Ask {
            prompt,
            conversation,
            ai_base_url,
            ai_model,
            ai_api_key,
            tools,
            no_redact,
            include_contact,
        } => {
            cmd_ask(
                &app,
                prompt,
                conversation.clone(),
                ai_base_url,
                ai_model,
                ai_api_key,
                tools,
                *no_redact,
                *include_contact,
            )
            .await?;
        }
        Command::AiConfig {
            ai_base_url,
            ai_model,
            ai_api_key,
            tools,
        } => {
            let assistant = AssistantService::new(app.store.clone(), app.secrets.clone());
            apply_ai_flags(
                &assistant,
                ai_base_url,
                ai_model,
                ai_api_key,
                tools,
                false,
                false,
            )?;
            print_ai_config(&assistant)?;
        }
        Command::Logout => {
            service.sign_out().await?;
            println!("تم تسجيل الخروج.");
        }
        Command::Forget { account_id } => {
            let id = match account_id {
                Some(id) => id.clone(),
                None => match service.store.last_account_id()? {
                    Some(id) => id,
                    None => bail!("لا يوجد حساب محفوظ."),
                },
            };
            service.forget_account(&id)?;
            println!("تم حذف الحساب {id} وكل بياناته.");
        }
        Command::Accounts => {
            let accounts = service.store.list_accounts()?;
            if accounts.is_empty() {
                println!("لا توجد حسابات.");
            }
            for a in accounts {
                println!(
                    "{} | {} | {} | {}",
                    a.account_id,
                    a.student_id,
                    a.display_name,
                    a.term.as_deref().unwrap_or("-")
                );
            }
        }
    }
    Ok(())
}
