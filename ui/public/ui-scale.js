// Applies the saved UI scale before the first paint (kept as an external
// script so the app's CSP `script-src 'self'` allows it).
(function () {
  try {
    var s = localStorage.getItem('cit.uiScale');
    var m = { normal: 1, large: 1.1, xlarge: 1.2, xxlarge: 1.3 };
    if (s && m[s]) document.documentElement.style.setProperty('--ui-scale', String(m[s]));
  } catch (e) {}
})();
