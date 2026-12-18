/**
 * Issue #1379: Proxy create_payment to the Soroban PaymentProcessor contract.
 *
 * This service builds and submits a Soroban contract invocation for
 * `create_payment` and returns the values needed by the REST API.
 */
import {
  Address,
  Contract,
  Keypair,
  TransactionBuilder,
  nativeToScVal,
  rpc,
} from "@stellar/stellar-sdk";

export interface CreateContractPaymentInput {
  merchantId: string;
  amount: number;
  currency: string;
  paymentId: string;
  metadata?: Record<string, string>;
}

export interface CreateContractPaymentResult {
  paymentId: string;
  depositAddress: string;
  expiresAt: string;
}

export interface PaymentContractServiceConfig {
  rpcUrl: string;
  networkPassphrase: string;
  contractId: string;
  signerSecret: string;
  /** Fallback deposit address when the contract does not return one. */
  depositAddress?: string;
  /** Payment expiry in seconds from now (default: 86400). */
  expirySecs?: number;
}

function requireConfig(name: string, value: string | undefined): string {
  if (!value) {
    throw new Error(`Missing required payment contract configuration: ${name}`);
  }
  return value;
}

function metadataToScVal(metadata: Record<string, string> | undefined) {
  const entries = Object.entries(metadata ?? {});
  return nativeToScVal(
    new Map(entries.map(([k, v]) => [nativeToScVal(k, { type: "string" }), nativeToScVal(v, { type: "string" })])),
  );
}

export async function createPaymentOnContract(
  input: CreateContractPaymentInput,
  cfg?: Partial<PaymentContractServiceConfig>,
): Promise<CreateContractPaymentResult> {
  const config: PaymentContractServiceConfig = {
    rpcUrl: requireConfig(
      "SOROBAN_RPC_URL",
      cfg?.rpcUrl ?? process.env.SOROBAN_RPC_URL ?? process.env.HORIZON_URL,
    ),
    networkPassphrase: requireConfig(
      "STELLAR_NETWORK_PASSPHRASE",
      cfg?.networkPassphrase ?? process.env.STELLAR_NETWORK_PASSPHRASE,
    ),
    contractId: requireConfig(
      "PAYMENT_PROCESSOR_CONTRACT_ID",
      cfg?.contractId ?? process.env.PAYMENT_PROCESSOR_CONTRACT_ID,
    ),
    signerSecret: requireConfig(
      "PAYMENT_CONTRACT_SIGNER_SECRET",
      cfg?.signerSecret ?? process.env.PAYMENT_CONTRACT_SIGNER_SECRET,
    ),
    depositAddress: cfg?.depositAddress ?? process.env.PAYMENT_DEPOSIT_ADDRESS,
    expirySecs: cfg?.expirySecs ?? Number(process.env.PAYMENT_EXPIRY_SECS || 86400),
  };

  const server = new rpc.Server(config.rpcUrl, {
    allowHttp: config.rpcUrl.startsWith("http://"),
  });
  const signer = Keypair.fromSecret(config.signerSecret);
  const source = await server.getAccount(signer.publicKey());
  const contract = new Contract(config.contractId);

  const expiresAt = Math.floor(Date.now() / 1000) + (config.expirySecs ?? 86400);
  const depositAddress = config.depositAddress || signer.publicKey();

  const op = contract.call(
    "create_payment",
    nativeToScVal(input.paymentId, { type: "string" }),
    new Address(input.merchantId).toScVal(),
    nativeToScVal(BigInt(input.amount), { type: "i128" }),
    nativeToScVal(input.currency, { type: "string" }),
    new Address(depositAddress).toScVal(),
    nativeToScVal(BigInt(expiresAt), { type: "u64" }),
    metadataToScVal(input.metadata),
  );

  const tx = new TransactionBuilder(source, {
    fee: "100",
    networkPassphrase: config.networkPassphrase,
  })
    .addOperation(op)
    .setTimeout(30)
    .build();

  const prepared = await server.prepareTransaction(tx);
  prepared.sign(signer);
  const sent = await server.sendTransaction(prepared);

  if (sent.status === "ERROR") {
    throw new Error(`Soroban RPC rejected create_payment transaction: ${sent.status}`);
  }

  // For pending/duplicate status we still return the deterministic payment details.
  // A production implementation would poll for SUCCESS and parse the return value.
  return {
    paymentId: input.paymentId,
    depositAddress,
    expiresAt: new Date(expiresAt * 1000).toISOString(),
  };
}
