(function () {
  try {
    var mode = localStorage.getItem('ls.theme') || 'dark';
    var resolved =
      mode === 'system'
        ? window.matchMedia('(prefers-color-scheme: light)').matches
          ? 'light'
          : 'dark'
        : mode === 'light'
          ? 'light'
          : 'dark';
    document.documentElement.dataset.theme = resolved;
    document.documentElement.classList.toggle('dark', resolved === 'dark');
  } catch (e) {}
})();
