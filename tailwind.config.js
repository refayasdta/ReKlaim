/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        paper: {
          canvas: "#F4F5F7",
          card: "#FBFCFE",
          subtle: "#ECEEF2",
          strong: "#E2E5EB",
          line: "#E3E5EA",
          lineStrong: "#D2D5DC",
        },
        charcoal: {
          900: "#1D1D1F",
          800: "#2C2C2E",
          700: "#3A3A3C",
          500: "#6E6E73",
          400: "#8E8E93",
        },
        tone: {
          sage: "#248A3D",
          sageBg: "#E5F5E9",
          ochre: "#B25000",
          ochreBg: "#F9EFE4",
          clay: "#C9342B",
          clayBg: "#F9E8E7",
        },
      },
      fontFamily: {
        sans: ['"IBM Plex Sans"', '"Degular"', "-apple-system", "sans-serif"],
        display: ['"Degular"', '"Degular Text"', '"IBM Plex Sans"', "sans-serif"],
      },
      boxShadow: {
        macos:
          "0 1px 2px rgba(29, 29, 31, 0.03), 0 8px 24px rgba(29, 29, 31, 0.04)",
        "macos-hover":
          "0 2px 4px rgba(29, 29, 31, 0.04), 0 12px 28px rgba(29, 29, 31, 0.06)",
        "macos-sheet":
          "0 24px 64px rgba(29, 29, 31, 0.16), 0 2px 8px rgba(29, 29, 31, 0.06)",
        "macos-pill":
          "0 1px 3px rgba(29, 29, 31, 0.08), 0 1px 1px rgba(29, 29, 31, 0.04)",
        "macos-knob":
          "inset 0 1px 0 rgba(251, 252, 254, 0.18), 0 10px 24px rgba(29, 29, 31, 0.18)",
      },
    },
  },
  plugins: [],
};
