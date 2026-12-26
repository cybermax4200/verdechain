import { IsIn, IsObject, IsString } from 'class-validator';
import { ContractAddresses } from '../stellar.service';

export const ALLOWED_CONTRACTS = [
  'productRegistry',
  'lifecycleTracker',
  'attestation',
  'greenTagCert',
  'verifierRegistry',
  'carbonOracle',
] as const;

export class PrepareTxDto {
  @IsIn(ALLOWED_CONTRACTS)
  contract!: keyof ContractAddresses;

  @IsString()
  method!: string;

  @IsObject()
  params!: Record<string, unknown>;
}

export class SubmitTxDto {
  @IsString()
  signedXdr!: string;
}
