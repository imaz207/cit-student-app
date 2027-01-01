<script lang="ts">
  import { onDestroy, tick } from 'svelte';
  import { app } from '../stores/app.svelte';
  import Icon from './Icon.svelte';

  let pin = $state('');
  let error = $state<string | null>(null);
  let busy = $state(false);
  let shake = $state(false);
  let retryAfter = $state(0);
  let inputEl = $state<HTMLInputElement | null>(null);
  let cooldownTimer: ReturnType<typeof setInterval> | null = null;
  let shakeTimer: number | null = null;

  const MAX = 8;

  function blocked(): boolean {
    return busy || retryAfter > 0;
  }

  function startCooldown(secs: number): void {
    if (cooldownTimer) clearInterval(cooldownTimer);
    retryAfter = Math.max(1, Math.ceil(secs));
    pin = '';
    cooldownTimer = setInterval(() => {
      retryAfter = Math.max(0, retryAfter - 1);
      if (retryAfter === 0) {
        if (cooldownTimer) clearInterval(cooldownTimer);
        cooldownTimer = null;
        void tick().then(() => inputEl?.focus());
      }
    }, 1000);
  }

  onDestroy(() => {
    if (cooldownTimer) clearInterval(cooldownTimer);
    if (shakeTimer !== null) window.clearTimeout(shakeTimer);
  });

  function press(digit: string): void {
    if (blocked()) return;
    error = null;
    if (pin.length >= MAX) return;
    pin += digit;
    if (pin.length === MAX) void submit();
  }

  function backspace(): void {
    if (blocked()) return;
    error = null;
    pin = pin.slice(0, -1);
  }

  function clear(): void {
    if (blocked()) return;
    pin = '';
    error = null;
  }

  async function submit(): Promise<void> {
    if (blocked()) return;
    if (pin.length < 4) {
      error = 'أدخل رمزاً من 4 إلى 8 أرقام.';
      return;
    }
    busy = true;
    error = null;
    const result = await app.verifyPin(pin);
    busy = false;
    if (!result.ok) {
      pin = '';
      shake = true;
      if (shakeTimer !== null) window.clearTimeout(shakeTimer);
      shakeTimer = window.setTimeout(() => {
        shake = false;
        shakeTimer = null;
      }, 420);
      if (result.throttled && result.retryAfterSecs) {
        error = null;
        startCooldown(result.retryAfterSecs);
      } else {
        error = result.message || 'رمز PIN غير صحيح. حاول مرة أخرى.';
        void tick().then(() => inputEl?.focus());
      }
    }
  }

  function onInput(e: Event): void {
    if (blocked()) return;
    const target = e.target as HTMLInputElement;
    const digits = target.value.replace(/\D/g, '').slice(0, MAX);
    pin = digits;
    error = null;
    if (digits.length === MAX) void submit();
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === 'Enter') {
      e.preventDefault();
      void submit();
    }
  }

  $effect(() => {
    void tick().then(() => inputEl?.focus());
  });
</script>

<div class="lock-page">
  <div class={{ 'lock-card': true, shake }}>
    <span class="lock-logo-wrap">
      <img class="lock-logo" src="/logo.png" alt="" />
    </span>
    <div class="lock-title">التطبيق مقفل</div>
    <p class="lock-sub">أدخل رمز PIN للمتابعة إلى بياناتك.</p>

    <form
      class="lock-form"
      onsubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <div class="pin-dots" aria-hidden="true">
        {#each [0, 1, 2, 3, 4, 5, 6, 7] as i (i)}
          <span class={{ filled: i < pin.length }}></span>
        {/each}
      </div>
      <input
        bind:this={inputEl}
        class="pin-input"
        type="password"
        inputmode="numeric"
        autocomplete="off"
        maxlength={MAX}
        value={pin}
        oninput={onInput}
        onkeydown={onKeydown}
        aria-label="رمز PIN"
        disabled={blocked()}
      />
      {#if retryAfter > 0}
        <div class="lock-error" role="status">
          <Icon name="alert" size={14} /> أعد المحاولة بعد {retryAfter} ثانية.
        </div>
      {:else if error}
        <div class="lock-error" role="alert"><Icon name="alert" size={14} /> {error}</div>
      {/if}
    </form>

    <div class="keypad" role="group" aria-label="لوحة الأرقام">
      {#each ['1', '2', '3', '4', '5', '6', '7', '8', '9'] as d (d)}
        <button type="button" class="key" onclick={() => press(d)} disabled={blocked()}>{d}</button>
      {/each}
      <button type="button" class="key key-soft" onclick={clear} disabled={blocked() || pin.length === 0} aria-label="مسح">
        مسح
      </button>
      <button type="button" class="key" onclick={() => press('0')} disabled={blocked()}>0</button>
      <button
        type="button"
        class="key key-soft"
        onclick={backspace}
        disabled={blocked() || pin.length === 0}
        aria-label="حذف"
      >
        <Icon name="chevron-left" size={18} />
      </button>
    </div>

    <button
      type="button"
      class="btn btn-primary lock-submit"
      onclick={submit}
      disabled={blocked() || pin.length < 4}
    >
      {#if retryAfter > 0}
        أعد المحاولة بعد {retryAfter} ثانية
      {:else if busy}
        <span class="spinner spinner-sm"></span>
        جارٍ التحقق…
      {:else}
        <Icon name="lock" size={16} /> فتح التطبيق
      {/if}
    </button>

    <div class="lock-foot">
      <button type="button" class="lock-theme" onclick={() => app.toggleTheme()}>
        <Icon name={app.theme === 'dark' ? 'sun' : 'moon'} size={15} />
        {app.theme === 'dark' ? 'المظهر الفاتح' : 'المظهر الداكن'}
      </button>
      <span class="lock-note">إذا نسيت الرمز فلا يمكن استعادته.</span>
    </div>
  </div>
</div>

<style>
  .lock-page {
    height: 100%;
    display: grid;
    place-items: center;
    padding: 24px;
    background:
      radial-gradient(60% 55% at 50% 25%, var(--login-glow-1, var(--accent-soft)), transparent 70%),
      var(--bg);
    color: var(--text);
    overflow-y: auto;
  }
  .lock-card {
    width: min(380px, 100%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 28px 26px 22px;
    border-radius: 22px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-lg);
  }
  .lock-card.shake {
    animation: lock-shake 0.4s ease;
  }
  .lock-logo-wrap {
    display: grid;
    place-items: center;
    width: 70px;
    height: 70px;
    border-radius: 22px;
    background: var(--accent-soft);
    border: 1px solid color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .lock-logo {
    width: 54px;
    height: 54px;
    border-radius: 17px;
    box-shadow: 0 12px 26px -12px rgba(251, 146, 60, 0.75);
  }
  .lock-title {
    margin-top: 4px;
    font-size: 20px;
    font-weight: 800;
    text-align: center;
  }
  .lock-sub {
    font-size: 12.5px;
    color: var(--text-muted);
    text-align: center;
    line-height: 1.7;
  }
  .lock-form {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }
  .pin-dots {
    display: flex;
    gap: 7px;
    direction: ltr;
    padding: 8px 0 2px;
  }
  .pin-dots span {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    border: 1.5px solid var(--border-strong);
    background: transparent;
    transition:
      background-color 0.12s ease,
      border-color 0.12s ease,
      transform 0.12s ease;
  }
  .pin-dots span.filled {
    background: var(--accent);
    border-color: var(--accent);
    transform: scale(1.08);
  }
  .pin-input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
    pointer-events: none;
  }
  .lock-error {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    font-weight: 600;
    color: var(--danger);
    text-align: center;
    line-height: 1.6;
  }
  .keypad {
    width: 100%;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
    direction: ltr;
    margin-top: 4px;
  }
  .key {
    height: 48px;
    border-radius: 13px;
    border: 1px solid var(--border);
    background: var(--bg-soft);
    color: var(--text);
    font-family: inherit;
    font-size: 19px;
    font-weight: 700;
    display: grid;
    place-items: center;
    transition:
      background-color 0.12s ease,
      border-color 0.12s ease,
      transform 0.08s ease;
  }
  .key:hover:not(:disabled) {
    background: var(--bg-hover);
    border-color: var(--border-strong);
  }
  .key:active:not(:disabled) {
    transform: scale(0.96);
  }
  .key:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .key-soft {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-muted);
    background: transparent;
  }
  .lock-submit {
    width: 100%;
    height: 42px;
    margin-top: 6px;
  }
  .lock-foot {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    margin-top: 6px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
  .lock-theme {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    font-family: inherit;
    font-size: 12px;
    font-weight: 600;
    padding: 4px 8px;
    border-radius: 8px;
    transition:
      color 0.12s ease,
      background-color 0.12s ease;
  }
  .lock-theme:hover {
    color: var(--text);
    background: var(--bg-soft);
  }
  .lock-note {
    font-size: 10.5px;
    color: var(--text-faint);
    text-align: center;
  }
  @keyframes lock-shake {
    0%,
    100% {
      transform: translateX(0);
    }
    20% {
      transform: translateX(-7px);
    }
    40% {
      transform: translateX(6px);
    }
    60% {
      transform: translateX(-4px);
    }
    80% {
      transform: translateX(3px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .lock-card.shake {
      animation: none;
    }
  }
</style>
