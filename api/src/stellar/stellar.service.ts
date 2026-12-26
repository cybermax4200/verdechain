import { Injectable } from '@nestjs/common';
import { Address, Keypair, nativeToScVal, xdr } from '@stellar/stellar-sdk';
import { SorobanClientService } from './soroban-client';

export interface ContractAddresses {
  productRegistry: string;
  lifecycleTracker: string;
  attestation: string;
  greenTagCert: string;
  verifierRegistry: string;
  carbonOracle: string;
}

@Injectable()
export class StellarService {
  constructor(
    private readonly sorobanClient: SorobanClientService,
    public readonly contractAddresses: ContractAddresses,
  ) {}

  async callContract(
    contractName: keyof ContractAddresses,
    method: string,
    args: xdr.ScVal[] = [],
    sourceKeypair?: Keypair,
  ): Promise<string> {
    const contractId = this.contractAddresses[contractName];
    if (!contractId) {
      throw new Error(`Contract address not configured: ${contractName}`);
    }
    return this.sorobanClient.callContract(contractId, method, args, sourceKeypair);
  }

  async simulateContract(
    contractName: keyof ContractAddresses,
    method: string,
    args: xdr.ScVal[] = [],
  ): Promise<xdr.ScVal> {
    const contractId = this.contractAddresses[contractName];
    if (!contractId) {
      throw new Error(`Contract address not configured: ${contractName}`);
    }
    return this.sorobanClient.simulateContract(contractId, method, args);
  }

  async getContractEvents(contractName: keyof ContractAddresses, startLedger?: number) {
    const contractId = this.contractAddresses[contractName];
    if (!contractId) {
      throw new Error(`Contract address not configured: ${contractName}`);
    }
    return this.sorobanClient.getContractEvents(contractId, startLedger);
  }

  async buildTransaction(
    contractName: keyof ContractAddresses,
    method: string,
    args: xdr.ScVal[],
    sourceKeypair: Keypair,
  ): Promise<string> {
    const contractId = this.contractAddresses[contractName];
    if (!contractId) {
      throw new Error(`Contract address not configured: ${contractName}`);
    }
    return this.sorobanClient.buildTransaction(contractId, method, args, sourceKeypair);
  }

  async prepareContractTransaction(
    contractName: keyof ContractAddresses,
    method: string,
    args: xdr.ScVal[],
    sourcePublicKey: string,
  ): Promise<string> {
    const contractId = this.contractAddresses[contractName];
    if (!contractId) {
      throw new Error(`Contract address not configured: ${contractName}`);
    }
    return this.sorobanClient.buildUnsignedTransaction(contractId, method, args, sourcePublicKey);
  }

  async submitSignedTransaction(signedXdr: string): Promise<{ hash: string; status: string }> {
    return this.sorobanClient.submitSignedXdr(signedXdr);
  }

  async signAndSend(xdr: string, keypair: Keypair): Promise<string> {
    return this.sorobanClient.signAndSend(xdr, keypair);
  }

  isConfigured(contractName: keyof ContractAddresses): boolean {
    const contractId = this.contractAddresses[contractName];
    return Boolean(contractId && contractId.length > 0 && !contractId.includes('REPLACE_ME'));
  }

  getContractId(contractName: keyof ContractAddresses): string {
    const contractId = this.contractAddresses[contractName];
    if (!contractId) {
      throw new Error(`Contract address not configured: ${contractName}`);
    }
    return contractId;
  }

  toAddressScVal(addressOrKey?: string): xdr.ScVal {
    if (!addressOrKey || addressOrKey.trim().length === 0) {
      throw new Error('Stellar address is required for ScVal encoding');
    }
    try {
      return Address.fromString(addressOrKey.trim()).toScVal();
    } catch {
      throw new Error(`Invalid Stellar address: ${addressOrKey}`);
    }
  }

  toStructScVal(fields: Record<string, xdr.ScVal>): xdr.ScVal {
    const entries = Object.entries(fields)
      .sort(([a], [b]) => a.localeCompare(b))
      .map(
        ([key, val]) =>
          new xdr.ScMapEntry({
            key: xdr.ScVal.scvSymbol(key),
            val,
          }),
      );
    return xdr.ScVal.scvMap(entries);
  }

  toEnumScVal(variant: string): xdr.ScVal {
    return xdr.ScVal.scvVec([xdr.ScVal.scvSymbol(variant)]);
  }

  toVecScVal(items: xdr.ScVal[]): xdr.ScVal {
    return xdr.ScVal.scvVec(items);
  }

  toProductMetadataScVal(params: {
    name: string;
    description: string;
    manufacturer: string;
    origin: string;
    batchNumber: string;
    ipfsHash: string;
    productType: string;
    materialList: string[];
    productionDate: number;
    expiryDate?: number;
  }): xdr.ScVal {
    return this.toStructScVal({
      batch_number: this.toStringScVal(params.batchNumber),
      description: this.toStringScVal(params.description),
      expiry_date: this.toU64ScVal(params.expiryDate ?? 0),
      ipfs_hash: this.toStringScVal(params.ipfsHash),
      manufacturer: this.toAddressScVal(params.manufacturer),
      material_list: this.toVecScVal(params.materialList.map((m) => this.toStringScVal(m))),
      name: this.toStringScVal(params.name),
      origin: this.toStringScVal(params.origin),
      product_type: this.toStringScVal(params.productType),
      production_date: this.toU64ScVal(params.productionDate),
    });
  }

  toLifecycleEventDataScVal(params: {
    stage: string;
    actor: string;
    location: string;
    description: string;
    energyUsed: number;
    fuelUsed: number;
    wasteGenerated: number;
    metadataIpfs: string;
  }): xdr.ScVal {
    return this.toStructScVal({
      actor: this.toAddressScVal(params.actor),
      description: this.toStringScVal(params.description),
      energy_used: this.toI128ScVal(Math.round(params.energyUsed)),
      fuel_used: this.toI128ScVal(Math.round(params.fuelUsed)),
      location: this.toStringScVal(params.location),
      metadata_ipfs: this.toStringScVal(params.metadataIpfs),
      stage: this.toEnumScVal(params.stage),
      waste_generated: this.toI128ScVal(Math.round(params.wasteGenerated)),
    });
  }

  toU64ScVal(value: number | bigint): xdr.ScVal {
    return nativeToScVal(BigInt(value), { type: 'u64' });
  }

  toI128ScVal(value: number | bigint): xdr.ScVal {
    return nativeToScVal(BigInt(value), { type: 'i128' });
  }

  toStringScVal(value: string): xdr.ScVal {
    return nativeToScVal(value, { type: 'string' });
  }

  toSymbolScVal(value: string): xdr.ScVal {
    return xdr.ScVal.scvSymbol(value);
  }
}
