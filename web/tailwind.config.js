/** Tailwind is a build tool; the Rust server embeds the generated CSS. */
module.exports = {
  content: ['./src/**/*.rs'],
  theme: { extend: {} },
  plugins: [function ({ addVariant }) { addVariant('light', '[data-theme="light"] &'); }],
};
