export interface ProfileData {
    id: number;
    user_id: number;
    phone: string | null;
    location: string | null;
    country: string | null;
    summary: string | null;
    skills: string[];
    created_at: string;
    updated_at: string;
}

export interface Education {
    id: number;
    user_id: number;
    institution: string;
    degree: string;
    field_of_study: string | null;
    start_date: string | null;
    end_date: string | null;
    description: string | null;
    created_at: string;
    updated_at: string;
}

export interface Experience {
    id: number;
    user_id: number;
    company: string;
    title: string;
    location: string | null;
    start_date: string;
    end_date: string | null;
    is_current: boolean;
    description: string | null;
    created_at: string;
    updated_at: string;
}

export interface Resume {
    id: number;
    user_id: number;
    original_name: string;
    mime_type: string;
    size: number;
    created_at: string;
    updated_at: string;
}

export interface ProfileResponse {
    user: {
        id: number;
        name: string;
        email: string;
        created_at: string;
        updated_at: string;
    };
    profile: ProfileData | null;
    educations: Education[];
    experiences: Experience[];
    skills: string[];
    resumes: Resume[];
}
