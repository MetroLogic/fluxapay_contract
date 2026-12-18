import test from 'node:test';
import assert from 'node:assert/strict';
import { FluxapayClient } from '../src/client.js';

function makeClient(fetchImpl: typeof fetch) {
  const estimator = { estimate: async () => ({ baseFee: '0', platformFee: '0' }) } as any;
  // @ts-ignore - override global fetch for test
  globalThis.fetch = fetchImpl;
  return new FluxapayClient(estimator, { indexerBaseUrl: 'https://indexer.example.com' });
}

test('getPaymentHistory calls indexer with merchant_id, limit, cursor and returns shaped result', async () => {
  const calls: Array<{ url: string; init?: RequestInit }> = [];
  const client = makeClient(async (url: any, init?: any) => {
    calls.push({ url: String(url), init });
    return new Response(JSON.stringify({
      data: [
        {
          payment_id: 'pay_1',
          merchant_id: 'm_1',
          amount: '1000000',
          currency: 'USDC',
          deposit_address: 'GADDR',
          created_at: 1700000000,
          expires_at: 1700003600,
          status: 'Pending',
          confirmed_at: null,
          payer_address: null,
          transaction_hash: null,
          payment_link_id: null,
          tip_enabled: false,
          tip_amount: null,
        },
      ],
      next_cursor: 'cursor_2',
      total: 1,
    }), { status: 200, headers: { 'content-type': 'application/json' } });
  });

  const result = await client.getPaymentHistory('m_1', { limit: 25, cursor: 'cursor_1' });

  assert.equal(calls.length, 1);
  const calledUrl = new URL(calls[0].url);
  assert.equal(calledUrl.origin + calledUrl.pathname, 'https://indexer.example.com/v1/payments');
  assert.equal(calledUrl.searchParams.get('merchant_id'), 'm_1');
  assert.equal(calledUrl.searchParams.get('limit'), '25');
  assert.equal(calledUrl.searchParams.get('cursor'), 'cursor_1');
  assert.equal(calls[0].init?.method, 'GET');

  assert.deepEqual(result, {
    payments: [
      {
        payment_id: 'pay_1',
        merchant_id: 'm_1',
        amount: '1000000',
        currency: 'USDC',
        deposit_address: 'GADDR',
        created_at: 1700000000,
        expires_at: 1700003600,
        status: 'Pending',
        confirmed_at: null,
        payer_address: null,
        transaction_hash: null,
        payment_link_id: null,
        tip_enabled: false,
        tip_amount: null,
      },
    ],
    nextCursor: 'cursor_2',
  });
});

test('getPaymentHistory returns nextCursor null when missing', async () => {
  const client = makeClient(async () => {
    return new Response(JSON.stringify({ data: [], next_cursor: null }), {
      status: 200,
      headers: { 'content-type': 'application/json' },
    });
  });

  const result = await client.getPaymentHistory('m_2');
  assert.deepEqual(result, { payments: [], nextCursor: null });
});
