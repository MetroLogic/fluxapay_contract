import test from 'node:test';
import assert from 'node:assert/strict';
import { FluxapayClient } from '../src/client.js';

test('createPayment estimates fees then invokes create_payment and returns result', async () => {
  const calls: any[] = [];
  const estimator = {
    estimate: async (params: any) => {
      calls.push({ kind: 'estimate', params });
      return { baseFee: '100', platformFee: '25' };
    },
  } as any;

  const paymentProcessor = {
    create_payment: async (args: any) => {
      calls.push({ kind: 'create_payment', args });
      return { txHash: 'tx_abc123' };
    },
  };

  const client = new FluxapayClient(estimator, { paymentProcessor });
  const result = await client.createPayment({
    paymentId: 'pay_1',
    merchantId: 'm_1',
    amount: 1000n,
    currency: 'USDC',
    depositAddress: 'GDEPOSIT',
  });

  assert.deepEqual(calls.map((c) => c.kind), ['estimate', 'create_payment']);
  assert.deepEqual(calls[0].params, { operation: 'create_payment', amount: 1000n, merchantId: 'm_1' });
  assert.deepEqual(calls[1].args, {
    payment_id: 'pay_1',
    merchant_id: 'm_1',
    amount: 1000n,
    currency: 'USDC',
    deposit_address: 'GDEPOSIT',
  });

  assert.deepEqual(result, {
    paymentId: 'pay_1',
    fee: { baseFee: 100n, platformFee: 25n, totalFee: 125n, currency: 'USDC' },
    txHash: 'tx_abc123',
  });
});

test('createPayment skips fee estimation when skipFeeEstimation is true', async () => {
  const calls: any[] = [];
  const estimator = {
    estimate: async (params: any) => {
      calls.push({ kind: 'estimate', params });
      return { baseFee: '100', platformFee: '25' };
    },
  } as any;
  const paymentProcessor = {
    create_payment: async (args: any) => {
      calls.push({ kind: 'create_payment', args });
      return { hash: 'tx_hash_only' };
    },
  };

  const client = new FluxapayClient(estimator, { paymentProcessor });
  const result = await client.createPayment({
    paymentId: 'pay_2',
    merchantId: 'm_2',
    amount: 500n,
    currency: 'USDC',
    depositAddress: 'GDEPOSIT2',
    skipFeeEstimation: true,
  });

  assert.deepEqual(calls.map((c) => c.kind), ['create_payment']);
  assert.deepEqual(result, {
    paymentId: 'pay_2',
    fee: { baseFee: 0n, platformFee: 0n, totalFee: 0n, currency: 'USDC' },
    txHash: 'tx_hash_only',
  });
});
