/* global document, localStorage, window */

(() => {
  const key = "ocelli.prefs";

  function applySavedTheme() {
    let theme = "dark";
    try {
      const prefs = JSON.parse(localStorage.getItem(key));
      if (prefs?.version === 1 && prefs.theme === "light") theme = "light";
    } catch {
      // Site storage may be unavailable or contain a refused document.
    }
    document.documentElement.dataset.viewerTheme = theme;
  }

  applySavedTheme();
  window.addEventListener("storage", (event) => {
    if (event.key === key || event.key === null) applySavedTheme();
  });
})();
