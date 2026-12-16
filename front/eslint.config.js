import js from '@eslint/js';
import ts from '@typescript-eslint/eslint-plugin';
import parser from '@typescript-eslint/parser';
import vue from 'eslint-plugin-vue';

const typed = ['src/**/*.ts', 'src/**/*.vue'];

export default [
  { ignores: ['src/services/apiV2.generated.ts'] },
  js.configs.recommended,
  ...vue.configs['flat/essential'],
  {
    files: typed,
    plugins: { '@typescript-eslint': ts },
    languageOptions: { parserOptions: { parser } },
    rules: {
      ...ts.configs['eslint-recommended'].overrides[0].rules,
      ...ts.configs.recommended.rules,
    },
  },
  { files: ['src/**/*.ts'], languageOptions: { parser } },
];
