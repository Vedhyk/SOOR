// Safari Bookmarklet for sending selected text from Safari to SOOR via `soor://bridge`.
// Kept outside the SOOR app bundle so SOOR UI stays 100% clean.
// Install: Save any page as a Safari bookmark, edit its URL, and paste the `javascript:` line below.
javascript:(()=>{const t=String(window.getSelection?.()||'').trim();location.href=t?'soor://bridge?text='+encodeURIComponent(t):'soor://bridge?action=dictate';})();
