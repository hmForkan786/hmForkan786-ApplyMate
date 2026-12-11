export interface JobSource {
    id: number;
    name: string;
    type: string | null;
    base_url: string | null;
}

export interface Job {
    id: number;
    job_source_id: number | null;
    source: JobSource | null;
    company_name: string;
    company_website: string | null;
    title: string;
    location: string | null;
    country: string | null;
    remote_type: 'remote' | 'on_site' | 'hybrid' | null;
    employment_type: string | null;
    salary_min: number | null;
    salary_max: number | null;
    salary_currency: string | null;
    salary_period: string | null;
    description: string;
    requirements: string | null;
    application_deadline: string | null;
    source_url: string | null;
    external_id: string | null;
    sponsorship_status: 'supported' | 'unavailable' | 'unknown';
    posted_at: string | null;
    created_at: string;
    updated_at: string;
}

export interface PaginatedJobs {
    data: Job[];
    current_page: number;
    last_page: number;
    per_page: number;
    total: number;
    from: number | null;
    to: number | null;
}
