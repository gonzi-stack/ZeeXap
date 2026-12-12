export default {
  extends: ["@commitlint/config-conventional"],
  rules: {
    "header-max-length": [2, "always", 100],
    "body-max-line-length": [1, "always", 200],
    "subject-case": [0],
    "subject-full-stop": [2, "never", "."]
  }
};
