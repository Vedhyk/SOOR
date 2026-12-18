// Self-hosted Khmer/English KHQR Checkout Page for SOOR (Angkor Basalt & Brass).
// Rendered directly by the Cloudflare Worker at `/soor/pay/:orderId`.

import { renderSVG } from "uqr"
import type { OrderRecord } from "./license"

function escapeHtml(input: string): string {
  return input
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;")
}

// SOOR Angkor 3-spire architectural mark (inline SVG, currentColor / Angkor Brass).
const SOOR_MARK_SVG = `<svg class="soor-mark" viewBox="0 0 24 24" width="22" height="22" fill="none" aria-hidden="true">
  <path d="M12 2.5L14 8.5H10L12 2.5Z" fill="currentColor"/>
  <path d="M6.5 6.5L8.2 11.5H4.8L6.5 6.5Z" fill="currentColor" opacity="0.86"/>
  <path d="M17.5 6.5L19.2 11.5H15.8L17.5 6.5Z" fill="currentColor" opacity="0.86"/>
  <rect x="4" y="13" width="16" height="2" rx="1" fill="currentColor"/>
  <rect x="2.5" y="16.5" width="19" height="2" rx="1" fill="currentColor" opacity="0.72"/>
  <rect x="1.5" y="20" width="21" height="1.8" rx="0.9" fill="currentColor" opacity="0.45"/>
</svg>`

const CHECK_ICON_SVG = `<svg class="status-icon" viewBox="0 0 20 20" width="16" height="16" fill="none" aria-hidden="true">
  <circle cx="10" cy="10" r="8.5" stroke="currentColor" stroke-width="1.6"/>
  <path d="M6.5 10.2L8.9 12.6L13.8 7.5" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>
</svg>`

export function renderCheckoutHtml(order: OrderRecord, statusApiPath: string, merchantName: string): string {
  const qrSvg = renderSVG(order.khqrPayload, { border: 2, ecc: "M" })
  const amountUsd = order.amountUsd.toFixed(2)
  const amountKhr = order.amountKhr.toLocaleString("en-US")
  const cadenceLabel =
    order.planId === "pro_monthly_kh"
      ? "Monthly (30 days)"
      : order.planId === "pro_yearly_kh"
        ? "Yearly (365 days)"
        : "Lifetime"
  const orderIdEsc = escapeHtml(order.orderId)
  const merchantEsc = escapeHtml(merchantName)
  const khqrEsc = escapeHtml(order.khqrPayload)
  const payLinkHtml = order.payLink
    ? `<a class="btn btn-primary" href="${escapeHtml(order.payLink)}" target="_blank" rel="noopener noreferrer">Open ABA Pay · បើក ABA Pay</a>`
    : ""
  const initialKeyHtml = order.licenseKey ? escapeHtml(order.licenseKey) : ""

  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>សូរ · SOOR KHQR Checkout (${orderIdEsc})</title>
  <style>
    :root {
      --bg: #110f0d;
      --bg-glow: radial-gradient(600px circle at 50% -10%, rgba(216, 168, 78, 0.12), transparent 65%);
      --surface: #191613;
      --surface-2: #221e1a;
      --border: rgba(242, 239, 233, 0.11);
      --border-brass: rgba(216, 168, 78, 0.28);
      --text: #f3efe8;
      --muted: #a69f93;
      --brass: #d8a84e;
      --brass-hover: #e2b765;
      --brass-ink: #141210;
      --ok: #5db87e;
      --ok-soft: rgba(93, 184, 126, 0.12);
      --err: #d96b6b;
      --radius: 16px;
      --ease: cubic-bezier(0.22, 1, 0.36, 1);
    }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      min-height: 100vh;
      display: flex;
      align-items: center;
      justify-content: center;
      padding: 20px;
      background-color: var(--bg);
      background-image: var(--bg-glow);
      color: var(--text);
      font-family: -apple-system, BlinkMacSystemFont, "Inter", "Koh Santepheap", "Noto Sans Khmer", sans-serif;
      -webkit-font-smoothing: antialiased;
    }
    .card {
      position: relative;
      width: 100%;
      max-width: 424px;
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: var(--radius);
      padding: 24px;
      overflow: hidden;
      animation: cardIn 360ms var(--ease) both;
    }
    .card::before {
      content: "";
      position: absolute;
      inset: 0 24px auto 24px;
      height: 1px;
      background: linear-gradient(90deg, transparent, var(--border-brass), transparent);
      pointer-events: none;
    }
    .header {
      display: flex;
      justify-content: space-between;
      align-items: center;
      gap: 12px;
      margin-bottom: 18px;
    }
    .brand-group {
      display: inline-flex;
      align-items: center;
      gap: 9px;
      color: var(--brass);
    }
    .brand {
      font-size: 17px;
      font-weight: 700;
      letter-spacing: 0.02em;
      color: var(--text);
    }
    .brand span { color: var(--brass); }
    .order-meta {
      text-align: right;
    }
    .order-id {
      font-size: 11px;
      color: var(--muted);
      font-family: ui-monospace, SFMono-Regular, monospace;
      letter-spacing: 0.02em;
    }
    .countdown {
      font-size: 11px;
      color: var(--muted);
      font-variant-numeric: tabular-nums;
      margin-top: 2px;
    }
    .price-row {
      display: flex;
      justify-content: space-between;
      align-items: baseline;
      background: var(--surface-2);
      border: 1px solid var(--border);
      border-radius: 12px;
      padding: 13px 16px;
      margin-bottom: 18px;
    }
    .price-main {
      font-size: 26px;
      font-weight: 700;
      color: var(--brass);
      font-variant-numeric: tabular-nums;
      letter-spacing: -0.02em;
    }
    .price-sub {
      font-size: 13px;
      color: var(--muted);
      font-variant-numeric: tabular-nums;
    }
    .qr-wrap {
      background: #ffffff;
      border-radius: 14px;
      padding: 16px;
      display: flex;
      flex-direction: column;
      align-items: center;
      margin-bottom: 16px;
      transition: opacity 280ms var(--ease), transform 280ms var(--ease);
    }
    .qr-wrap.is-paid {
      opacity: 0.45;
      transform: scale(0.98);
    }
    .qr-header {
      width: 100%;
      display: flex;
      justify-content: space-between;
      align-items: center;
      color: #141210;
      font-size: 13px;
      font-weight: 600;
      margin-bottom: 10px;
    }
    .khqr-badge {
      background: #c81d25;
      color: #ffffff;
      font-size: 11px;
      font-weight: 700;
      letter-spacing: 0.06em;
      padding: 3px 8px;
      border-radius: 6px;
    }
    .qr-svg {
      width: 224px;
      height: 224px;
      display: block;
    }
    .qr-svg svg { width: 100%; height: 100%; display: block; }
    .qr-hint {
      margin-top: 10px;
      font-size: 12px;
      color: #4a453f;
      text-align: center;
    }
    .actions {
      display: flex;
      flex-direction: column;
      gap: 10px;
      margin-bottom: 16px;
    }
    .actions.is-hidden { display: none; }
    .btn {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      width: 100%;
      min-height: 44px;
      padding: 10px 16px;
      border-radius: 10px;
      font-size: 14px;
      font-weight: 600;
      text-decoration: none;
      cursor: pointer;
      border: 1px solid var(--border);
      background: var(--surface-2);
      color: var(--text);
      transition: transform 140ms var(--ease), background-color 160ms var(--ease), border-color 160ms var(--ease);
    }
    .btn:hover { border-color: rgba(242, 239, 233, 0.24); background: #2a2520; }
    .btn:active { transform: scale(0.985); }
    .btn-primary {
      background: var(--brass);
      color: var(--brass-ink);
      border-color: transparent;
    }
    .btn-primary:hover { background: var(--brass-hover); border-color: transparent; }
    .btn:focus-visible { outline: 2px solid var(--brass); outline-offset: 2px; }
    .status-pill {
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 8px;
      font-size: 13px;
      color: var(--muted);
      text-align: center;
      line-height: 1.45;
      padding: 10px 12px;
      border-radius: 10px;
      background: rgba(242, 239, 233, 0.03);
      border: 1px solid var(--border);
      transition: color 220ms var(--ease), background-color 220ms var(--ease), border-color 220ms var(--ease);
    }
    .status-pill.ok {
      color: var(--ok);
      background: var(--ok-soft);
      border-color: rgba(93, 184, 126, 0.28);
      font-weight: 600;
    }
    .status-pill.err {
      color: var(--err);
      border-color: rgba(217, 107, 107, 0.28);
    }
    .pulse-dot {
      width: 8px;
      height: 8px;
      border-radius: 999px;
      background: var(--brass);
      flex-shrink: 0;
      animation: pulse 1.8s var(--ease) infinite;
    }
    .status-pill.ok .pulse-dot,
    .status-pill.err .pulse-dot { display: none; }
    .status-icon { display: none; flex-shrink: 0; }
    .status-pill.ok .status-icon { display: block; }
    .key-box {
      display: none;
      margin-top: 14px;
      background: var(--surface-2);
      border: 1px solid var(--border-brass);
      border-radius: 12px;
      padding: 14px;
      animation: keyReveal 320ms var(--ease) both;
    }
    .key-box.visible { display: block; }
    .key-label {
      font-size: 11px;
      font-weight: 600;
      letter-spacing: 0.06em;
      text-transform: uppercase;
      color: var(--brass);
      margin-bottom: 8px;
    }
    .key-code {
      margin: 0 0 12px 0;
      padding: 10px 12px;
      border-radius: 8px;
      background: rgba(17, 15, 13, 0.72);
      border: 1px solid var(--border);
      font-family: ui-monospace, SFMono-Regular, monospace;
      font-size: 11.5px;
      line-height: 1.5;
      color: var(--text);
      white-space: pre-wrap;
      overflow-wrap: anywhere;
      word-break: break-all;
      user-select: all;
    }
    .sig-footer {
      margin-top: 16px;
      padding-top: 12px;
      border-top: 1px solid var(--border);
      display: flex;
      justify-content: space-between;
      align-items: center;
      font-size: 11px;
      color: var(--muted);
    }
    @keyframes cardIn {
      from { opacity: 0; transform: translateY(10px) scale(0.99); }
      to { opacity: 1; transform: translateY(0) scale(1); }
    }
    @keyframes keyReveal {
      from { opacity: 0; transform: translateY(6px); }
      to { opacity: 1; transform: translateY(0); }
    }
    @keyframes pulse {
      0%, 100% { opacity: 1; transform: scale(1); }
      50% { opacity: 0.35; transform: scale(0.82); }
    }
    @media (prefers-reduced-motion: reduce) {
      *, *::before, *::after {
        animation-duration: 0.01ms !important;
        animation-iteration-count: 1 !important;
        transition-duration: 0.01ms !important;
      }
    }
  </style>
</head>
<body>
  <main class="card">
    <header class="header">
      <div class="brand-group">
        ${SOOR_MARK_SVG}
        <div class="brand">សូរ · <span>SOOR</span></div>
      </div>
      <div class="order-meta">
        <div class="order-id">${orderIdEsc}</div>
        <div class="countdown" id="countdown-text">15:00</div>
      </div>
    </header>
    <div class="price-row">
      <div class="price-main">$${amountUsd}</div>
      <div class="price-sub">${amountKhr} KHR · ${cadenceLabel}</div>
    </div>
    <section class="qr-wrap" id="qr-section" aria-label="ABA Bakong KHQR">
      <div class="qr-header">
        <span>${merchantEsc}</span>
        <span class="khqr-badge">KHQR</span>
      </div>
      <div class="qr-svg">${qrSvg}</div>
      <div class="qr-hint">ស្កេនជាមួយ ABA Mobile ឬ Bakong · Scan with ABA / Bakong</div>
    </section>
    <div class="actions" id="pay-actions">
      ${payLinkHtml}
      <button type="button" class="btn" id="copy-khqr">Copy KHQR string</button>
    </div>
    <div class="status-pill" id="status-pill" role="status" aria-live="polite">
      <span class="pulse-dot" aria-hidden="true"></span>
      ${CHECK_ICON_SVG}
      <span id="status-text">កំពុងរង់ចាំការទូទាត់… Waiting for payment confirmation</span>
    </div>
    <section class="key-box ${order.status === "paid" ? "visible" : ""}" id="key-box">
      <div class="key-label">Offline Ed25519 License Key</div>
      <pre class="key-code" id="key-code">${initialKeyHtml}</pre>
      <button type="button" class="btn btn-primary" id="copy-key">Copy license key</button>
    </section>
    <footer class="sig-footer">
      <span>SOOR Khmer Voice · Local-first</span>
      <span>Offline Ed25519 Verified</span>
    </footer>
  </main>
  <script>
    (function () {
      const orderId = ${JSON.stringify(order.orderId)};
      const expiresAt = ${JSON.stringify(order.expiresAt)};
      const statusUrl = ${JSON.stringify(statusApiPath)} + "?orderId=" + encodeURIComponent(orderId);
      const khqrPayload = ${JSON.stringify(khqrEsc)};
      const statusPill = document.getElementById("status-pill");
      const statusText = document.getElementById("status-text");
      const qrSection = document.getElementById("qr-section");
      const payActions = document.getElementById("pay-actions");
      const countdownEl = document.getElementById("countdown-text");
      const keyBox = document.getElementById("key-box");
      const keyCode = document.getElementById("key-code");
      const copyKhqrBtn = document.getElementById("copy-khqr");
      const copyKeyBtn = document.getElementById("copy-key");

      copyKhqrBtn.addEventListener("click", function () {
        navigator.clipboard.writeText(khqrPayload).then(function () {
          copyKhqrBtn.textContent = "Copied KHQR";
          setTimeout(function () { copyKhqrBtn.textContent = "Copy KHQR string"; }, 2000);
        });
      });

      copyKeyBtn.addEventListener("click", function () {
        navigator.clipboard.writeText(keyCode.textContent || "").then(function () {
          copyKeyBtn.textContent = "Copied license key";
          setTimeout(function () { copyKeyBtn.textContent = "Copy license key"; }, 2000);
        });
      });

      let pollTimer = null;
      let tickTimer = null;

      function updateCountdown() {
        const left = Math.max(0, expiresAt - Math.floor(Date.now() / 1000));
        const mins = String(Math.floor(left / 60)).padStart(2, "0");
        const secs = String(left % 60).padStart(2, "0");
        countdownEl.textContent = left > 0 ? "Expires " + mins + ":" + secs : "Expired";
      }

      function showPaid(key) {
        if (pollTimer) clearInterval(pollTimer);
        if (tickTimer) clearInterval(tickTimer);
        countdownEl.textContent = "Paid";
        qrSection.classList.add("is-paid");
        payActions.classList.add("is-hidden");
        statusText.textContent = "ទូទាត់ជោគជ័យ! SOOR នឹងដោះសោដោយស្វ័យប្រវត្តិ · Payment confirmed!";
        statusPill.className = "status-pill ok";
        if (key) {
          keyCode.textContent = key;
          keyBox.classList.add("visible");
        }
      }

      if (${JSON.stringify(order.status)} === "paid") {
        showPaid(${JSON.stringify(order.licenseKey ?? "")});
        return;
      }

      updateCountdown();
      tickTimer = setInterval(updateCountdown, 1000);

      async function poll() {
        try {
          const res = await fetch(statusUrl, { cache: "no-store" });
          if (!res.ok) return;
          const data = await res.json();
          if (data.status === "paid") {
            showPaid(data.licenseKey);
          } else if (data.status === "expired") {
            if (pollTimer) clearInterval(pollTimer);
            if (tickTimer) clearInterval(tickTimer);
            countdownEl.textContent = "Expired";
            statusText.textContent = "Order expired. Return to SOOR to generate a new KHQR.";
            statusPill.className = "status-pill err";
          }
        } catch (_) {}
      }

      pollTimer = setInterval(poll, 4000);
    })();
  </script>
</body>
</html>`
}
