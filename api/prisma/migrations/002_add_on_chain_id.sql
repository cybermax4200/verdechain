-- Add optional on-chain Soroban sequential IDs to align DB records with contract storage
ALTER TABLE "certificates" ADD COLUMN IF NOT EXISTS "onChainId" INTEGER;
ALTER TABLE "verifiers" ADD COLUMN IF NOT EXISTS "onChainId" INTEGER;
ALTER TABLE "attestation_records" ADD COLUMN IF NOT EXISTS "onChainId" INTEGER;
