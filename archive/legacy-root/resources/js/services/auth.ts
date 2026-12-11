import axios from 'axios';
import api from './api';
import type { AuthResponse, User } from '@/types/auth';

/**
 * Fetch the CSRF cookie required for stateful (session) POST requests.
 * Axios automatically attaches the X-XSRF-TOKEN header afterwards.
 */
export async function fetchCsrfCookie(): Promise<void> {
    await axios.get('/sanctum/csrf-cookie');
}

export async function register(data: {
    name: string;
    email: string;
    password: string;
    password_confirmation: string;
}): Promise<AuthResponse> {
    await fetchCsrfCookie();
    const { data: response } = await api.post<AuthResponse>('/auth/register', data);
    return response;
}

export async function login(data: {
    email: string;
    password: string;
}): Promise<AuthResponse> {
    await fetchCsrfCookie();
    const { data: response } = await api.post<AuthResponse>('/auth/login', data);
    return response;
}

export async function logout(): Promise<void> {
    await fetchCsrfCookie();
    await api.post('/auth/logout');
}

export async function fetchCurrentUser(): Promise<User | null> {
    const { data } = await api.get<{ user: User }>('/auth/me');
    return data.user;
}
