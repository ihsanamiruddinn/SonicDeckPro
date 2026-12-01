/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        studio: {
          bg: "#0D0F12",
          panel: "#161A20",
          elevated: "#1E232B",
          border: "rgba(255, 255, 255, 0.07)",
          emerald: "#10B981",
          cyan: "#06B6D4",
          amber: "#F59E0B",
          danger: "#EF4444"
        }
      },
      fontFamily: {
        sans: ["Inter", "system-ui", "-apple-system", "sans-serif"],
        mono: ["JetBrains Mono", "Fira Code", "Consolas", "monospace"]
      },
      boxShadow: {
        "glow-emerald": "0 0 24px -4px rgba(16, 185, 129, 0.42)",
        "glow-cyan": "0 0 24px -4px rgba(6, 182, 212, 0.42)",
        "studio-card": "0 10px 30px -10px rgba(0, 0, 0, 0.65)"
      }
    }
  },
  plugins: []
};