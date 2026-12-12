export default [
  {
    ignores: ["target/**", "node_modules/**", "crates/**", ".husky/**"]
  },
  {
    files: ["**/*.js", "**/*.mjs", "**/*.cjs"],
    languageOptions: {
      ecmaVersion: 2023,
      sourceType: "module"
    },
    rules: {
      "no-unused-vars": "error",
      "no-undef": "error",
      "no-console": "off",
      eqeqeq: "error",
      "prefer-const": "error"
    }
  }
];
