/**
 * Issue #1375: merkle batch leaf-count validation.
 */
import { test, describe } from "node:test";
import assert from "node:assert/strict";

import { buildMerkleTree, MAX_BATCH_LEAVES, type MerkleLeaf } from "../src/merkle.js";

function leaf(index: number): MerkleLeaf {
  return {
    index,
    recipient: "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
    amount: 1n,
    token: "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC",
  };
}

describe("buildMerkleTree leaf limit (Issue #1375)", () => {
  test("accepts a batch at exactly the limit and rejects limit + 1", () => {
    // Use a small custom limit to keep the test fast while exercising the guard.
    const limit = 3;
    const atLimit = [leaf(0), leaf(1), leaf(2)];
    const overLimit = [leaf(0), leaf(1), leaf(2), leaf(3)];

    const tree = buildMerkleTree(atLimit, limit);
    assert.equal(tree.leaves.length, 3);

    assert.throws(
      () => buildMerkleTree(overLimit, limit),
      new Error("batch exceeds on-chain leaf limit of 3"),
    );
  });

  test("default limit is the on-chain MAX_BATCH_LEAVES constant", () => {
    assert.equal(MAX_BATCH_LEAVES, 10_000);
  });
});
