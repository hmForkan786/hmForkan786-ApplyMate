import api from './api';
import type { HealthResponse } from '@/types/api';

export type { HealthResponse };

/**
 * GET /api/v1/health
 */
export async function checkHealth(): Promise<{ data: HealthResponse }> {
    return api.get<HealthResponse>('/health');
}
