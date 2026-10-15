import { type Config } from "tailwindcss";
import typography from "@tailwindcss/typography";

export default {
  content: ["./src/**/*.{astro,ts}"],
  plugins: [typography],
} satisfies Config;
