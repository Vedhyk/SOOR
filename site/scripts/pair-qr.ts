import { renderUnicode } from "uqr";
import { buildPairingDeepLink } from "../src/agy-relay-protocol";

const relayBase =
  process.env.SOOR_RELAY_URL ?? "https://soor-agy-relay.soor-kh.workers.dev";
const accountArg = process.argv[2]?.trim();

interface PairResponse {
  ok: boolean;
  account?: string;
  token?: string;
  pairLink?: string | null;
  desktopUrl?: string;
  mobileUrl?: string;
  error?: string;
}

const endpoint = `${relayBase.replace(/\/+$/, "")}/v1/pair`;
const res = await fetch(endpoint, {
  method: "POST",
  headers: { "Content-Type": "application/json" },
  body: JSON.stringify(accountArg ? { account: accountArg } : {}),
});

const data = (await res.json()) as PairResponse;
if (!res.ok || !data.ok || !data.account || !data.token) {
  console.error("Failed to create pairing credentials:", data.error ?? res.statusText);
  process.exit(1);
}

const wssBase = relayBase.replace(/^https:/i, "wss:").replace(/^http:/i, "ws:");
const pairLink =
  data.pairLink ?? buildPairingDeepLink(wssBase, data.account, data.token);

if (!pairLink) {
  console.error("Failed to build soor://pair deep link");
  process.exit(1);
}

console.log("\nSOOR Pairing QR Code (scan in iPhone app → Scan pairing QR):\n");
console.log(renderUnicode(pairLink));
console.log("\nAccount:   ", data.account);
console.log("Pair link: ", pairLink);
if (data.desktopUrl) {
  console.log("Desktop:   ", data.desktopUrl);
}
console.log();
