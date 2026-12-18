import { Router, type Request, type Response } from "express";
import { requireAuth } from "../middleware/auth";
import {
  createContractPaymentSchema,
  validateBody,
} from "../middleware/validateBody";
import {
  createPaymentOnContract,
  type CreateContractPaymentInput,
  type CreateContractPaymentResult,
} from "../services/paymentContract";

export type CreatePaymentOnContract = (
  input: CreateContractPaymentInput,
) => Promise<CreateContractPaymentResult>;

export function createPaymentsContractRouter(deps?: {
  createPaymentOnContract?: CreatePaymentOnContract;
}): Router {
  const router = Router();
  const createPayment = deps?.createPaymentOnContract ?? createPaymentOnContract;

  router.post(
    "/payments",
    requireAuth,
    validateBody(createContractPaymentSchema),
    async (req: Request, res: Response) => {
      try {
        const result = await createPayment({
          merchantId: req.body.merchantId,
          amount: req.body.amount,
          currency: req.body.currency,
          paymentId: req.body.paymentId,
          metadata: req.body.metadata,
        });

        return res.status(201).json({
          paymentId: result.paymentId,
          depositAddress: result.depositAddress,
          expiresAt: result.expiresAt,
        });
      } catch (error) {
        const message = error instanceof Error ? error.message : "Failed to create payment";
        return res.status(502).json({
          error: "payment_creation_failed",
          message,
        });
      }
    },
  );

  return router;
}
