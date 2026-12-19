import api from '@/services/api';

export interface ManagedUser {
    id: number;
    name: string;
    email: string;
    roles: string[];
    is_super_admin: boolean;
    status: 'active' | 'suspended';
    suspended_at: string | null;
    created_at: string | null;
    updated_at: string | null;
}

export interface UserListParams {
    search?: string;
    role?: string;
    status?: string;
    per_page?: number;
    page?: number;
}

export interface UserListResponse {
    data: ManagedUser[];
    links: { first: string | null; last: string | null; prev: string | null; next: string | null };
    meta: { current_page: number; last_page: number; per_page: number; total: number };
}

export interface UserPayload {
    name?: string;
    email?: string;
    password?: string;
    password_confirmation?: string;
    role?: string;
}

export const userService = {
    list: (params: UserListParams) => api.get<UserListResponse>('/admin/users', { params }),
    show: (id: number) => api.get<{ data: ManagedUser }>(`/admin/users/${id}`),
    create: (payload: UserPayload) => api.post<{ data: ManagedUser }>('/admin/users', payload),
    update: (id: number, payload: UserPayload) => api.patch<{ data: ManagedUser }>(`/admin/users/${id}`, payload),
    suspend: (id: number) => api.post(`/admin/users/${id}/suspend`),
    restore: (id: number) => api.post(`/admin/users/${id}/restore`),
    assignRole: (id: number, role: string) => api.post<{ data: ManagedUser }>(`/admin/users/${id}/role`, { role }),
};
