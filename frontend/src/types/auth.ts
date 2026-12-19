export interface User {
    id: number;
    name: string;
    email: string;
    is_admin: boolean;
    role_names: string[];
    permission_names: string[];
    is_super_admin: boolean;
    email_verified_at: string | null;
    created_at: string;
    updated_at: string;
}

export interface AuthResponse {
    user: User;
    message: string;
}
