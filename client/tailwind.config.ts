import { type Config } from "tailwindcss";
import typography from "@tailwindcss/typography";

export default {
  content: [
    "./src/**/*.{astro,ts,tsx,js,jsx}",
  ],
  plugins: [typography],
} satisfies Config;
