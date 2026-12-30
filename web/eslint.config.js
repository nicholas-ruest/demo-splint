import js from '@eslint/js';
import ts from 'typescript-eslint';
export default ts.config({ files: ['src/**/*.ts'], ignores: ['src/wasm/**'], extends: [js.configs.recommended, ...ts.configs.strict], rules: { '@typescript-eslint/no-non-null-assertion': 'off', 'no-undef': 'off' } });
