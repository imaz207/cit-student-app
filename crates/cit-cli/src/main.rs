//! Developer CLI to smoke-test `cit-core` (and later `cit-ai`) without the GUI.
//!
//! Examples:
//!   cit-cli login --student-id 999999999 --password ****
//!   cit-cli sync
//!   cit-cli status
//!   cit-cli dump --section timetable
//!   cit-cli logout
//!   cit-cli forget

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use cit_core::client::DEFAULT_BASE_URL;
use cit_core::models::Section;
use cit_core::secrets::{MemorySecretStore, SecretStore, WindowsSecretStore};
use cit_core::store::Store;
use cit_core::sync::{SectionOutcome, SyncEvent, SyncReport};
use cit_core::{service, CitService};
use clap::{Parser, Subcommand};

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

fn data_dir(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = explicit {
        return dir;
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("cit-student-app");
    }
    PathBuf::from(".cit-data")
}

fn build_service(cli: &Cli) -> Result<CitService> {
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
    Ok(CitService::with_options(
        store,
        secrets,
        base_url,
        Duration::from_millis(300),
    ))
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

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();
    let service = build_service(&cli)?;

    match &cli.command {
        Command::Login {
            student_id,
            password,
        } => {
            let progress = |ev: SyncEvent| print_progress(ev);
            let report = service
                .sign_in(student_id, password, Some(&progress))
                .await
                .map_err(|e| anyhow::anyhow!("{}", e))?;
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
                let size = if section == Section::Dashboard {
                    cached.dashboard.is_some()
                } else if section == Section::Timetable {
                    cached.timetable.is_some()
                } else if section == Section::Exams {
                    cached.exams.is_some()
                } else if section == Section::Courses {
                    cached.courses.is_some()
                } else if section == Section::Transcript {
                    cached.transcript.is_some()
                } else if section == Section::Plan {
                    cached.plan.is_some()
                } else if section == Section::Contact {
                    cached.contact.is_some()
                } else {
                    cached.result.is_some()
                };
                println!(
                    "  {:<10} الحالة: {:<11} متوفر: {:<5} آخر جلب: {}",
                    section.key(),
                    status,
                    if size { "نعم" } else { "لا" },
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
