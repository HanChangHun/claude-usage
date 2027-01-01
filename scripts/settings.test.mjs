import test from 'node:test';
import assert from 'node:assert/strict';
import * as settings from '../app/src/settings.js';

// Installed copies have choices saved under these names. Under another name the
// widget would start with its defaults again.
test('the stored choices keep their names', () => {
  const keys = Object.entries(settings).filter(([name]) => name.endsWith('_KEY'));
  assert.deepEqual(Object.fromEntries(keys), {
    CODEX_KEY: 'codex-usage-enabled',
    ANTIGRAVITY_KEY: 'antigravity-usage-enabled',
    LOCAL_API_KEY: 'local-api-enabled',
    COMBINE_KEY: 'combine-windows',
    SHOW_FABLE_KEY: 'show-fable-weekly',
    ORDER_KEY: 'provider-order',
    REFRESH_KEY: 'refresh-interval-secs',
    PIN_KEY: 'always-on-top',
  });
});
