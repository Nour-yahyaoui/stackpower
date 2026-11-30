/** Tailwind is only a build tool; the Rust server embeds the generated CSS. */
module.exports = {
  content: ['./src/**/*.rs'],
  theme: { extend: {} },
  plugins: [],
};
