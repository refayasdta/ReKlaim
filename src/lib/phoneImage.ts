import type { DeviceTelemetry } from "../types/device";

/**
 * Resolves a real photograph of the connected Android smartphone.
 * Matches specific models first, then matches the OEM brand's bundled studio cutout
 * so real images appear immediately offline and online with zero broken placeholders.
 */
export function resolvePhoneImage(telemetry: DeviceTelemetry): string {
  const combined = `${telemetry.marketingName} ${telemetry.model} ${telemetry.deviceCodename} ${telemetry.brand} ${telemetry.manufacturer}`.toLowerCase();

  if (combined.includes("poco") || combined.includes("duchamp")) {
    return "/phones/poco-x6-pro.png";
  }
  if (combined.includes("redmi") || combined.includes("tapas")) {
    return "/phones/redmi-note-12.png";
  }
  if (combined.includes("xiaomi") || telemetry.oemProfile.catalogKey === "xiaomi") {
    return "/phones/redmi-note-12.png";
  }
  if (combined.includes("a54") || combined.includes("samsung") || telemetry.oemProfile.catalogKey === "samsung") {
    return "/phones/galaxy-a54.png";
  }
  if (
    combined.includes("realme") ||
    combined.includes("oppo") ||
    combined.includes("oneplus") ||
    combined.includes("rmx") ||
    telemetry.oemProfile.catalogKey === "oplus"
  ) {
    return "/phones/realme-12-pro.png";
  }
  if (combined.includes("moto") || combined.includes("cancunf")) {
    return "/phones/moto-g54.png";
  }

  return "/phones/pixel-generic.png";
}
