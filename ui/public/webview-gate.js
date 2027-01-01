// Blocks the app on Android System WebView older than Chromium 111, which
// lacks the CSS color-mix() and 100dvh features used by the bundled styles.
// Loaded as an external classic script so the app CSP `script-src 'self'`
// allows it; keep this file ES5-compatible and avoid modern CSS.
(function () {
  var supported = false;
  try {
    var css = window.CSS;
    supported = !!(
      css &&
      typeof css.supports === 'function' &&
      css.supports('color', 'color-mix(in srgb, red, blue)') &&
      css.supports('height', '100dvh')
    );
  } catch (e) {
    supported = false;
  }
  if (supported) return;

  window.__CIT_WEBVIEW_BLOCKED__ = true;

  function render() {
    var host = document.getElementById('app');
    if (!host) host = document.body;
    if (!host) return;

    var container = document.createElement('div');
    container.setAttribute('dir', 'rtl');
    container.setAttribute('lang', 'ar');
    container.setAttribute('role', 'alert');
    container.style.display = 'block';
    container.style.boxSizing = 'border-box';
    container.style.width = '100%';
    container.style.minHeight = '100vh';
    container.style.margin = '0';
    container.style.padding = '24px';
    container.style.backgroundColor = '#f6f3ee';
    container.style.color = '#1f2328';
    container.style.fontFamily = 'Tahoma, Arial, sans-serif';
    container.style.fontSize = '18px';
    container.style.lineHeight = '1.7';
    container.style.textAlign = 'right';

    var card = document.createElement('div');
    card.style.display = 'block';
    card.style.maxWidth = '560px';
    card.style.margin = '0 auto';
    card.style.padding = '20px';
    card.style.backgroundColor = '#ffffff';
    card.style.border = '1px solid #d0d7de';
    card.style.borderRadius = '12px';

    var title = document.createElement('h1');
    title.style.margin = '0 0 12px 0';
    title.style.fontSize = '22px';
    title.style.lineHeight = '1.5';
    title.textContent = 'تطبيق الطالب يحتاج إلى تحديث مكوّن عرض النظام';

    var intro = document.createElement('p');
    intro.style.margin = '0 0 12px 0';
    intro.textContent =
      'مكوّن Android System WebView على جهازك قديم، ولذلك لا يمكن عرض التطبيق بشكل صحيح.';

    var steps = document.createElement('ol');
    steps.style.margin = '0 0 12px 0';
    steps.style.paddingRight = '22px';
    steps.style.paddingLeft = '0';

    var stepTexts = [
      'افتح متجر Google Play على جهازك.',
      'ابحث عن تطبيق Android System WebView (أو عرض نظام Android).',
      'اضغط على زر تحديث وانتظر انتهاء التحديث.',
      'أعد فتح تطبيق الطالب.'
    ];
    for (var i = 0; i < stepTexts.length; i++) {
      var li = document.createElement('li');
      li.style.marginBottom = '6px';
      li.textContent = stepTexts[i];
      steps.appendChild(li);
    }

    var note = document.createElement('p');
    note.style.margin = '0';
    note.style.fontSize = '15px';
    note.style.color = '#57606a';
    note.textContent =
      'يتطلب التطبيق الإصدار 111 أو أحدث من Android System WebView (Chromium 111).';

    card.appendChild(title);
    card.appendChild(intro);
    card.appendChild(steps);
    card.appendChild(note);
    container.appendChild(card);

    host.innerHTML = '';
    host.appendChild(container);
  }

  if (document.body) {
    render();
  } else {
    document.addEventListener('DOMContentLoaded', render, false);
  }
})();
