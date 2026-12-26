import { BadRequestException, Body, Controller, Post, Request, UseGuards } from '@nestjs/common';
import { ApiBearerAuth, ApiOperation, ApiTags } from '@nestjs/swagger';
import { xdr } from '@stellar/stellar-sdk';
import { JwtAuthGuard } from '../auth/guards/jwt-auth.guard';
import { PrepareTxDto, SubmitTxDto } from './dto/stellar-tx.dto';
import { ContractAddresses, StellarService } from './stellar.service';

@ApiTags('Stellar Transactions')
@Controller('stellar/tx')
export class StellarController {
  constructor(private readonly stellarService: StellarService) {}

  @Post('prepare')
  @UseGuards(JwtAuthGuard)
  @ApiBearerAuth()
  @ApiOperation({ summary: 'Prepare unsigned Soroban tx for Freighter signing' })
  async prepare(
    @Request() req: { user?: { sub?: string } },
    @Body() dto: PrepareTxDto,
  ): Promise<{ unsignedXdr: string; contract: keyof ContractAddresses; method: string }> {
    const sourcePublicKey = req.user?.sub;
    if (!sourcePublicKey) {
      throw new BadRequestException('Authenticated Stellar public key is required');
    }

    const args = this.encodeMethodArgs(dto.contract, dto.method, dto.params, sourcePublicKey);
    const unsignedXdr = await this.stellarService.prepareContractTransaction(
      dto.contract,
      dto.method,
      args,
      sourcePublicKey,
    );

    return { unsignedXdr, contract: dto.contract, method: dto.method };
  }

  @Post('submit')
  @UseGuards(JwtAuthGuard)
  @ApiBearerAuth()
  @ApiOperation({ summary: 'Submit a Freighter-signed Soroban transaction XDR' })
  async submit(@Body() dto: SubmitTxDto): Promise<{ hash: string; status: string }> {
    return this.stellarService.submitSignedTransaction(dto.signedXdr);
  }

  private encodeMethodArgs(
    contract: keyof ContractAddresses,
    method: string,
    params: Record<string, unknown>,
    callerPublicKey: string,
  ): xdr.ScVal[] {
    if (contract === 'productRegistry' && method === 'register_product') {
      return [
        this.stellarService.toAddressScVal(callerPublicKey),
        this.stellarService.toProductMetadataScVal({
          name: String(params.name ?? ''),
          description: String(params.description ?? ''),
          manufacturer: callerPublicKey,
          origin: String(params.originCountry ?? params.origin ?? 'Unknown'),
          batchNumber: String(params.batchNumber ?? ''),
          ipfsHash: String(params.ipfsHash ?? ''),
          productType: String(params.productType ?? 'General'),
          materialList: Array.isArray(params.materialList) ? params.materialList.map(String) : [],
          productionDate: Number(params.productionDate ?? Math.floor(Date.now() / 1000)),
          expiryDate: Number(params.expiryDate ?? 0),
        }),
      ];
    }

    if (contract === 'lifecycleTracker' && method === 'record_event') {
      return [
        this.stellarService.toAddressScVal(callerPublicKey),
        this.stellarService.toU64ScVal(Number(params.productId ?? 0)),
        this.stellarService.toLifecycleEventDataScVal({
          stage: String(params.stage ?? 'RawMaterialExtraction'),
          actor: callerPublicKey,
          location: String(params.location ?? ''),
          description: String(params.description ?? ''),
          energyUsed: Number(params.energyUsed ?? 0),
          fuelUsed: Number(params.fuelUsed ?? 0),
          wasteGenerated: Number(params.wasteGenerated ?? 0),
          metadataIpfs: String(params.metadataIpfs ?? ''),
        }),
      ];
    }

    if (contract === 'attestation' && method === 'approve_attestation') {
      return [
        this.stellarService.toAddressScVal(callerPublicKey),
        this.stellarService.toU64ScVal(Number(params.attestationId ?? 0)),
      ];
    }

    if (contract === 'greenTagCert' && method === 'revoke_certificate') {
      return [
        this.stellarService.toAddressScVal(callerPublicKey),
        this.stellarService.toU64ScVal(Number(params.certificateId ?? 0)),
        this.stellarService.toStringScVal(String(params.reason ?? '')),
      ];
    }

    throw new BadRequestException(`Unsupported method: ${contract}.${method}`);
  }
}
