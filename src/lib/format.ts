export function formatBytes(bytes: number, decimals = 1): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "0.0 GB";
  }
  const gb = bytes / (1024 * 1024 * 1024);
  if (gb >= 1) {
    return `${gb.toFixed(decimals)} GB`;
  }
  const mb = bytes / (1024 * 1024);
  return `${mb.toFixed(0)} MB`;
}

export function formatPercent(value: number): string {
  if (!Number.isFinite(value) || value < 0) {
    return "0%";
  }
  return `${Math.round(value)}%`;
}

export function transportLabel(transport: "usb" | "wireless" | "mock"): string {
  switch (transport) {
    case "usb":
      return "USB";
    case "wireless":
      return "Wi-Fi";
    case "mock":
      return "Sim";
  }
}
