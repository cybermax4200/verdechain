import axios, { AxiosInstance, AxiosRequestConfig } from 'axios';
import type { SDKConfig } from './types';

const DEFAULT_CONFIG: Partial<SDKConfig> = {
  apiUrl: 'http://localhost:3000',
  networkPassphrase: 'Test SDF Network ; September 2015',
};

export class VerdeChainClient {
  private client: AxiosInstance;
  private authToken: string | null = null;
  public readonly config: SDKConfig;

  constructor(config: Partial<SDKConfig> = {}) {
    this.config = { ...DEFAULT_CONFIG, ...config } as SDKConfig;

    if (!this.config.apiUrl) {
      throw new Error('VerdeChainClient: apiUrl is required');
    }

    this.client = axios.create({
      baseURL: this.config.apiUrl,
      timeout: 15000,
      headers: { 'Content-Type': 'application/json' },
    });

    this.client.interceptors.request.use((config) => {
      if (this.authToken) {
        config.headers.Authorization = `Bearer ${this.authToken}`;
      }
      return config;
    });

    this.client.interceptors.response.use(
      (response) => response,
      (error) => {
        if (error.response?.status === 401) {
          this.authToken = null;
        }
        return Promise.reject(error);
      },
    );
  }

  setAuthToken(token: string | null): void {
    this.authToken = token;
  }

  getAuthToken(): string | null {
    return this.authToken;
  }

  async request<T>(config: AxiosRequestConfig): Promise<T> {
    const response = await this.client.request<T>(config);
    return response.data;
  }

  async authenticateWithSep10(
    publicKey: string,
    signChallengeFn: (challengeXdr: string) => Promise<string>,
  ): Promise<string> {
    const { challengeXdr } = await this.request<{ challengeXdr: string }>({
      method: 'POST',
      url: '/auth/challenge',
      data: { publicKey },
    });
    const signedXdr = await signChallengeFn(challengeXdr);
    const { jwt } = await this.request<{ jwt: string }>({
      method: 'POST',
      url: '/auth/verify',
      data: { signedXdr },
    });
    this.setAuthToken(jwt);
    return jwt;
  }

  async prepareTransaction(
    contract: string,
    method: string,
    params: Record<string, unknown>,
  ): Promise<{ unsignedXdr: string; contract: string; method: string }> {
    return this.request({
      method: 'POST',
      url: '/stellar/tx/prepare',
      data: { contract, method, params },
    });
  }

  async submitSignedTransaction(signedXdr: string): Promise<{ hash: string; status: string }> {
    return this.request({
      method: 'POST',
      url: '/stellar/tx/submit',
      data: { signedXdr },
    });
  }

  async executeWithWallet(
    contract: string,
    method: string,
    params: Record<string, unknown>,
    signTxFn: (unsignedXdr: string) => Promise<string>,
  ): Promise<{ hash: string; status: string }> {
    const { unsignedXdr } = await this.prepareTransaction(contract, method, params);
    const signedXdr = await signTxFn(unsignedXdr);
    return this.submitSignedTransaction(signedXdr);
  }
}
