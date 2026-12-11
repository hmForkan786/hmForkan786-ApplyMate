<script setup lang="ts">
import { onMounted, ref, computed } from 'vue';
import PageHeading from '@/components/common/PageHeading.vue';
import { useAuthStore } from '@/stores/auth';
import {
    fetchProfile,
    updateProfile,
    addSkill,
    removeSkill,
    createEducation,
    updateEducation,
    deleteEducation,
    createExperience,
    updateExperience,
    deleteExperience,
    uploadResume,
    deleteResume,
    resumeDownloadUrl,
    analyzeResume,
    fetchLatestAnalysis,
    applySuggestions,
} from '@/services/profile';
import type {
    Education,
    Experience,
    ProfileData,
    Resume,
} from '@/types/profile';

const auth = useAuthStore();

// ---------- State ----------
const loading = ref(true);
const savingProfile = ref(false);
const error = ref('');
const success = ref('');

const profile = ref<ProfileData | null>(null);
const educations = ref<Education[]>([]);
const experiences = ref<Experience[]>([]);
const skills = ref<string[]>([]);
const resumes = ref<Resume[]>([]);

// Personal info form
const form = ref({
    name: '',
    email: '',
    phone: '',
    location: '',
    country: '',
    summary: '',
});

// Skill input
const newSkill = ref('');

// Education form
const showEduForm = ref(false);
const editingEduId = ref<number | null>(null);
const eduForm = ref({
    institution: '',
    degree: '',
    field_of_study: '',
    start_date: '',
    end_date: '',
    description: '',
});

// Experience form
const showExpForm = ref(false);
const editingExpId = ref<number | null>(null);
const expForm = ref({
    company: '',
    title: '',
    location: '',
    start_date: '',
    end_date: '',
    is_current: false,
    description: '',
});

// Resume upload
const uploadingResume = ref(false);
const resumeError = ref('');

// ---------- Computed ----------
const completion = computed(() => {
    let score = 0;
    const total = 10;
    if (form.value.name) score++;
    if (form.value.email) score++;
    if (form.value.phone) score++;
    if (form.value.location) score++;
    if (form.value.country) score++;
    if (form.value.summary) score++;
    if (skills.value.length > 0) score++;
    if (educations.value.length > 0) score++;
    if (experiences.value.length > 0) score++;
    if (resumes.value.length > 0) score++;
    return Math.round((score / total) * 100);
});

// ---------- Load ----------
async function load(): Promise<void> {
    loading.value = true;
    error.value = '';
    try {
        const data = await fetchProfile();
        profile.value = data.profile;
        educations.value = data.educations ?? [];
        experiences.value = data.experiences ?? [];
        skills.value = data.skills ?? [];
        resumes.value = data.resumes ?? [];
        form.value.name = data.user.name;
        form.value.email = data.user.email;
        form.value.phone = data.profile?.phone ?? '';
        form.value.location = data.profile?.location ?? '';
        form.value.country = data.profile?.country ?? '';
        form.value.summary = data.profile?.summary ?? '';
        if (auth.user) {
            auth.setUser({ ...auth.user, name: data.user.name, email: data.user.email });
        }
    } catch {
        error.value = 'Failed to load profile.';
    } finally {
        loading.value = false;
    }
}

onMounted(async () => {
    await load();
    try {
        analysis.value = await fetchLatestAnalysis();
    } catch {
        // no prior analysis; ignore
    }
});

// ---------- Profile save ----------
async function saveProfile(): Promise<void> {
    savingProfile.value = true;
    error.value = '';
    success.value = '';
    try {
        const data = await updateProfile({
            name: form.value.name,
            email: form.value.email,
            phone: form.value.phone || null,
            location: form.value.location || null,
            country: form.value.country || null,
            summary: form.value.summary || null,
            skills: skills.value,
        });
        profile.value = data.profile;
        skills.value = data.skills ?? skills.value;
        success.value = 'Profile saved.';
    } catch (e: unknown) {
        const resp = (e as { response?: { data?: { errors?: Record<string, string[]> } } })?.response;
        if (resp?.data?.errors) {
            const first = Object.values(resp.data.errors)[0]?.[0];
            error.value = first ?? 'Failed to save profile.';
        } else {
            error.value = 'Failed to save profile.';
        }
    } finally {
        savingProfile.value = false;
    }
}

// ---------- Skills ----------
async function handleAddSkill(): Promise<void> {
    const s = newSkill.value.trim();
    if (!s) return;
    try {
        skills.value = await addSkill(s);
        newSkill.value = '';
    } catch {
        error.value = 'Failed to add skill.';
    }
}
async function handleRemoveSkill(s: string): Promise<void> {
    try {
        skills.value = await removeSkill(s);
    } catch {
        error.value = 'Failed to remove skill.';
    }
}

// ---------- Education ----------
function resetEduForm(): void {
    eduForm.value = { institution: '', degree: '', field_of_study: '', start_date: '', end_date: '', description: '' };
    editingEduId.value = null;
}
function startEditEdu(e: Education): void {
    editingEduId.value = e.id;
    eduForm.value = {
        institution: e.institution,
        degree: e.degree,
        field_of_study: e.field_of_study ?? '',
        start_date: e.start_date ?? '',
        end_date: e.end_date ?? '',
        description: e.description ?? '',
    };
    showEduForm.value = true;
}
async function submitEdu(): Promise<void> {
    try {
        const payload = {
            institution: eduForm.value.institution,
            degree: eduForm.value.degree,
            field_of_study: eduForm.value.field_of_study || null,
            start_date: eduForm.value.start_date || null,
            end_date: eduForm.value.end_date || null,
            description: eduForm.value.description || null,
        };
        if (editingEduId.value) {
            const updated = await updateEducation(editingEduId.value, payload);
            const idx = educations.value.findIndex((x) => x.id === editingEduId.value);
            if (idx !== -1) educations.value[idx] = updated;
        } else {
            const created = await createEducation(payload);
            educations.value.unshift(created);
        }
        showEduForm.value = false;
        resetEduForm();
    } catch (e: unknown) {
        const resp = (e as { response?: { data?: { errors?: Record<string, string[]> } } })?.response;
        error.value = resp?.data?.errors
            ? Object.values(resp.data.errors)[0]?.[0] ?? 'Failed to save education.'
            : 'Failed to save education.';
    }
}
async function removeEdu(id: number): Promise<void> {
    try {
        await deleteEducation(id);
        educations.value = educations.value.filter((x) => x.id !== id);
    } catch {
        error.value = 'Failed to delete education.';
    }
}

// ---------- Experience ----------
function resetExpForm(): void {
    expForm.value = { company: '', title: '', location: '', start_date: '', end_date: '', is_current: false, description: '' };
    editingExpId.value = null;
}
function startEditExp(e: Experience): void {
    editingExpId.value = e.id;
    expForm.value = {
        company: e.company,
        title: e.title,
        location: e.location ?? '',
        start_date: e.start_date,
        end_date: e.end_date ?? '',
        is_current: e.is_current,
        description: e.description ?? '',
    };
    showExpForm.value = true;
}
async function submitExp(): Promise<void> {
    try {
        const payload = {
            company: expForm.value.company,
            title: expForm.value.title,
            location: expForm.value.location || null,
            start_date: expForm.value.start_date,
            end_date: expForm.value.is_current ? null : (expForm.value.end_date || null),
            is_current: expForm.value.is_current,
            description: expForm.value.description || null,
        };
        if (editingExpId.value) {
            const updated = await updateExperience(editingExpId.value, payload);
            const idx = experiences.value.findIndex((x) => x.id === editingExpId.value);
            if (idx !== -1) experiences.value[idx] = updated;
        } else {
            const created = await createExperience(payload);
            experiences.value.unshift(created);
        }
        showExpForm.value = false;
        resetExpForm();
    } catch (e: unknown) {
        const resp = (e as { response?: { data?: { errors?: Record<string, string[]> } } })?.response;
        error.value = resp?.data?.errors
            ? Object.values(resp.data.errors)[0]?.[0] ?? 'Failed to save experience.'
            : 'Failed to save experience.';
    }
}
async function removeExp(id: number): Promise<void> {
    try {
        await deleteExperience(id);
        experiences.value = experiences.value.filter((x) => x.id !== id);
    } catch {
        error.value = 'Failed to delete experience.';
    }
}

// ---------- Resumes ----------
async function handleResumeUpload(event: Event): Promise<void> {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    resumeError.value = '';
    uploadingResume.value = true;
    try {
        const created = await uploadResume(file);
        resumes.value.unshift(created);
    } catch (e: unknown) {
        const resp = (e as { response?: { data?: { errors?: Record<string, string[]>; message?: string } } })?.response;
        resumeError.value = resp?.data?.errors?.file?.[0] ?? resp?.data?.message ?? 'Upload failed.';
    } finally {
        uploadingResume.value = false;
        input.value = '';
    }
}
async function handleDeleteResume(id: number): Promise<void> {
    try {
        await deleteResume(id);
        resumes.value = resumes.value.filter((r) => r.id !== id);
    } catch {
        resumeError.value = 'Failed to delete resume.';
    }
}
// Resume analysis
const analyzing = ref(false);
const analysisError = ref('');
const analysis = ref<any>(null);
const approved = ref<Set<number>>(new Set());

async function handleAnalyze(resumeId: number): Promise<void> {
    analysisError.value = '';
    analyzing.value = true;
    try {
        analysis.value = await analyzeResume(resumeId);
        approved.value = new Set();
    } catch (e: unknown) {
        const resp = (e as { response?: { data?: { message?: string } } })?.response;
        analysisError.value = resp?.data?.message ?? 'Analysis failed.';
    } finally {
        analyzing.value = false;
    }
}

function toggleApproved(i: number): void {
    if (approved.value.has(i)) approved.value.delete(i);
    else approved.value.add(i);
    approved.value = new Set(approved.value);
}

async function applyApproved(): Promise<void> {
    if (!analysis.value?.suggestions?.length) return;
    const chosen = analysis.value.suggestions.filter((_: any, i: number) => approved.value.has(i));
    if (chosen.length === 0) return;
    try {
        await applySuggestions(chosen);
        await load();
        success.value = 'Suggestions applied.';
    } catch {
        error.value = 'Failed to apply suggestions.';
    }
}

function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
</script>

<template>
    <div>
        <PageHeading
            title="My Profile"
            description="Your personal info, skills, experience, and resumes used for job matching."
        />

        <!-- Loading -->
        <div v-if="loading" class="rounded-xl border border-slate-200 bg-white p-8 text-center shadow-sm">
            <p class="text-sm text-slate-500">Loading profile…</p>
        </div>

        <template v-else>
            <!-- Alerts -->
            <p v-if="error" class="mb-4 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-700" role="alert">
                {{ error }}
            </p>
            <p v-if="success" class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2 text-sm text-emerald-700" role="status">
                {{ success }}
            </p>

            <!-- Profile completion -->
            <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex items-center justify-between">
                    <h2 class="text-sm font-medium text-slate-700">Profile completion</h2>
                    <span class="text-sm font-semibold text-emerald-600">{{ completion }}%</span>
                </div>
                <div class="mt-3 h-2 w-full overflow-hidden rounded-full bg-slate-100">
                    <div
                        class="h-full rounded-full bg-emerald-500 transition-all"
                        :style="{ width: completion + '%' }"
                    ></div>
                </div>
            </section>

            <!-- Personal info -->
            <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Personal information</h2>
                <div class="mt-4 grid grid-cols-1 gap-4 sm:grid-cols-2">
                    <div>
                        <label class="block text-sm font-medium text-slate-700">Name</label>
                        <input v-model="form.name" type="text" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                    </div>
                    <div>
                        <label class="block text-sm font-medium text-slate-700">Email</label>
                        <input v-model="form.email" type="email" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                    </div>
                    <div>
                        <label class="block text-sm font-medium text-slate-700">Phone</label>
                        <input v-model="form.phone" type="tel" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                    </div>
                    <div>
                        <label class="block text-sm font-medium text-slate-700">Location</label>
                        <input v-model="form.location" type="text" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                    </div>
                    <div class="sm:col-span-2">
                        <label class="block text-sm font-medium text-slate-700">Country</label>
                        <input v-model="form.country" type="text" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                    </div>
                    <div class="sm:col-span-2">
                        <label class="block text-sm font-medium text-slate-700">Professional summary</label>
                        <textarea v-model="form.summary" rows="4" class="mt-1.5 block w-full rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"></textarea>
                    </div>
                </div>
                <div class="mt-4 flex justify-end">
                    <button
                        type="button"
                        :disabled="savingProfile"
                        class="rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-900 transition-colors hover:bg-emerald-400 disabled:cursor-not-allowed disabled:opacity-60"
                        @click="saveProfile"
                    >
                        {{ savingProfile ? 'Saving…' : 'Save profile' }}
                    </button>
                </div>
            </section>

            <!-- Skills -->
            <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Skills</h2>
                <div class="mt-3 flex flex-wrap gap-2">
                    <span
                        v-for="s in skills"
                        :key="s"
                        class="inline-flex items-center gap-1 rounded-full bg-emerald-50 px-3 py-1 text-xs font-medium text-emerald-700 ring-1 ring-inset ring-emerald-200"
                    >
                        {{ s }}
                        <button type="button" class="text-emerald-500 hover:text-emerald-700" aria-label="Remove skill" @click="handleRemoveSkill(s)">×</button>
                    </span>
                    <span v-if="skills.length === 0" class="text-sm text-slate-400">No skills added yet.</span>
                </div>
                <div class="mt-4 flex gap-2">
                    <input
                        v-model="newSkill"
                        type="text"
                        placeholder="Add a skill"
                        class="block flex-1 rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"
                        @keyup.enter="handleAddSkill"
                    />
                    <button
                        type="button"
                        class="rounded-lg bg-slate-900 px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-slate-800"
                        @click="handleAddSkill"
                    >
                        Add
                    </button>
                </div>
            </section>

            <!-- Education -->
            <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex items-center justify-between">
                    <h2 class="text-base font-semibold text-slate-900">Education</h2>
                    <button
                        type="button"
                        class="text-sm font-medium text-emerald-600 hover:text-emerald-500"
                        @click="showEduForm = true; resetEduForm()"
                    >
                        + Add
                    </button>
                </div>

                <div v-if="showEduForm" class="mt-4 rounded-lg border border-slate-200 bg-slate-50 p-4">
                    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                        <input v-model="eduForm.institution" placeholder="Institution" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        <input v-model="eduForm.degree" placeholder="Degree" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        <input v-model="eduForm.field_of_study" placeholder="Field of study" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        <input v-model="eduForm.start_date" type="date" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        <input v-model="eduForm.end_date" type="date" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        <textarea v-model="eduForm.description" placeholder="Description" rows="2" class="sm:col-span-2 rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"></textarea>
                    </div>
                    <div class="mt-3 flex justify-end gap-2">
                        <button type="button" class="rounded-lg px-3 py-1.5 text-sm text-slate-600 hover:bg-slate-100" @click="showEduForm = false; resetEduForm()">Cancel</button>
                        <button type="button" class="rounded-lg bg-emerald-500 px-3 py-1.5 text-sm font-semibold text-slate-900 hover:bg-emerald-400" @click="submitEdu">
                            {{ editingEduId ? 'Update' : 'Add' }}
                        </button>
                    </div>
                </div>

                <ul class="mt-4 divide-y divide-slate-100">
                    <li v-for="e in educations" :key="e.id" class="flex items-start justify-between gap-4 py-3 first:pt-0">
                        <div>
                            <p class="text-sm font-medium text-slate-900">{{ e.degree }} — {{ e.institution }}</p>
                            <p v-if="e.field_of_study" class="text-xs text-slate-500">{{ e.field_of_study }}</p>
                            <p class="text-xs text-slate-400">
                                {{ e.start_date ?? '' }}{{ e.start_date || e.end_date ? ' – ' : '' }}{{ e.end_date ?? 'Present' }}
                            </p>
                            <p v-if="e.description" class="mt-1 text-xs text-slate-600">{{ e.description }}</p>
                        </div>
                        <div class="flex shrink-0 gap-2">
                            <button type="button" class="text-xs text-slate-500 hover:text-slate-800" @click="startEditEdu(e)">Edit</button>
                            <button type="button" class="text-xs text-red-500 hover:text-red-700" @click="removeEdu(e.id)">Delete</button>
                        </div>
                    </li>
                    <li v-if="educations.length === 0 && !showEduForm" class="py-3 text-sm text-slate-400">
                        No education added yet.
                    </li>
                </ul>
            </section>

            <!-- Experience -->
            <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <div class="flex items-center justify-between">
                    <h2 class="text-base font-semibold text-slate-900">Work experience</h2>
                    <button
                        type="button"
                        class="text-sm font-medium text-emerald-600 hover:text-emerald-500"
                        @click="showExpForm = true; resetExpForm()"
                    >
                        + Add
                    </button>
                </div>

                <div v-if="showExpForm" class="mt-4 rounded-lg border border-slate-200 bg-slate-50 p-4">
                    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                        <input v-model="expForm.company" placeholder="Company" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        <input v-model="expForm.title" placeholder="Title" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        <input v-model="expForm.location" placeholder="Location" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        <input v-model="expForm.start_date" type="date" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500" />
                        <input v-model="expForm.end_date" type="date" :disabled="expForm.is_current" class="rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500 disabled:opacity-50" />
                        <label class="flex items-center gap-2 text-sm text-slate-600">
                            <input v-model="expForm.is_current" type="checkbox" class="rounded border-slate-300 text-emerald-500 focus:ring-emerald-500" />
                            Currently working here
                        </label>
                        <textarea v-model="expForm.description" placeholder="Description" rows="2" class="sm:col-span-2 rounded-lg border-slate-300 text-sm shadow-sm focus:border-emerald-500 focus:ring-emerald-500"></textarea>
                    </div>
                    <div class="mt-3 flex justify-end gap-2">
                        <button type="button" class="rounded-lg px-3 py-1.5 text-sm text-slate-600 hover:bg-slate-100" @click="showExpForm = false; resetExpForm()">Cancel</button>
                        <button type="button" class="rounded-lg bg-emerald-500 px-3 py-1.5 text-sm font-semibold text-slate-900 hover:bg-emerald-400" @click="submitExp">
                            {{ editingExpId ? 'Update' : 'Add' }}
                        </button>
                    </div>
                </div>

                <ul class="mt-4 divide-y divide-slate-100">
                    <li v-for="e in experiences" :key="e.id" class="flex items-start justify-between gap-4 py-3 first:pt-0">
                        <div>
                            <p class="text-sm font-medium text-slate-900">{{ e.title }} — {{ e.company }}</p>
                            <p v-if="e.location" class="text-xs text-slate-500">{{ e.location }}</p>
                            <p class="text-xs text-slate-400">
                                {{ e.start_date }} – {{ e.is_current ? 'Present' : (e.end_date ?? '') }}
                            </p>
                            <p v-if="e.description" class="mt-1 text-xs text-slate-600">{{ e.description }}</p>
                        </div>
                        <div class="flex shrink-0 gap-2">
                            <button type="button" class="text-xs text-slate-500 hover:text-slate-800" @click="startEditExp(e)">Edit</button>
                            <button type="button" class="text-xs text-red-500 hover:text-red-700" @click="removeExp(e.id)">Delete</button>
                        </div>
                    </li>
                    <li v-if="experiences.length === 0 && !showExpForm" class="py-3 text-sm text-slate-400">
                        No experience added yet.
                    </li>
                </ul>
            </section>

            <!-- Resumes -->
            <section class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Resumes</h2>
                <p class="mt-1 text-xs text-slate-500">PDF or DOCX, up to 5 MB. Stored privately.</p>

                <p v-if="resumeError" class="mt-3 rounded-lg border border-red-200 bg-red-50 px-3 py-2 text-xs text-red-700" role="alert">
                    {{ resumeError }}
                </p>

                <div class="mt-4">
                    <label
                        class="inline-flex cursor-pointer items-center rounded-lg bg-slate-900 px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-slate-800"
                    >
                        <input
                            type="file"
                            accept=".pdf,.docx,application/pdf,application/vnd.openxmlformats-officedocument.wordprocessingml.document"
                            class="hidden"
                            :disabled="uploadingResume"
                            @change="handleResumeUpload"
                        />
                        {{ uploadingResume ? 'Uploading…' : 'Upload resume' }}
                    </label>
                </div>

                <ul class="mt-4 divide-y divide-slate-100">
                    <li v-for="r in resumes" :key="r.id" class="flex items-center justify-between gap-4 py-3 first:pt-0">
                        <div class="min-w-0">
                            <p class="truncate text-sm font-medium text-slate-900">{{ r.original_name }}</p>
                            <p class="text-xs text-slate-400">{{ r.mime_type }} · {{ formatBytes(r.size) }}</p>
                        </div>
                        <div class="flex shrink-0 gap-3">
                            <button
                                type="button"
                                :disabled="analyzing"
                                class="text-xs font-medium text-indigo-600 hover:text-indigo-800 disabled:opacity-50"
                                @click="handleAnalyze(r.id)"
                            >
                                {{ analyzing ? 'Analyzing…' : 'Analyze' }}
                            </button>
                            <a
                                :href="resumeDownloadUrl(r.id)"
                                class="text-xs font-medium text-emerald-600 hover:text-emerald-500"
                                target="_blank"
                                rel="noopener"
                            >
                                Download
                            </a>
                            <button type="button" class="text-xs text-red-500 hover:text-red-700" @click="handleDeleteResume(r.id)">
                                Delete
                            </button>
                        </div>
                    </li>
                    <li v-if="resumes.length === 0" class="py-3 text-sm text-slate-400">
                        No resumes uploaded yet.
                    </li>
                </ul>
            </section>

            <!-- Resume analysis -->
            <section v-if="analysis" class="mb-6 rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
                <h2 class="text-base font-semibold text-slate-900">Resume analysis</h2>
                <p v-if="analysis.is_mock || analysis.generated_by_provider === 'mock'" class="mt-2 rounded-lg border border-amber-200 bg-amber-50 px-3 py-2 text-xs text-amber-900">
                    Mock-generated analysis ({{ analysis.generated_by_model || 'mock-model' }}). No external AI was used; verify every extracted field before use.
                </p>
                <p v-else-if="analysis.generated_by_provider" class="mt-2 text-xs text-slate-500">
                    Generated by {{ analysis.generated_by_provider }}{{ analysis.generated_by_model ? ` (${analysis.generated_by_model})` : '' }}.
                </p>
                <p v-if="analysisError" class="mt-2 text-xs text-red-600">{{ analysisError }}</p>

                <div v-if="analysis.extracted" class="mt-4 space-y-4">
                    <div v-if="analysis.extracted.summary">
                        <p class="text-xs font-medium text-slate-700">Summary</p>
                        <p class="mt-1 text-sm text-slate-600">{{ analysis.extracted.summary }}</p>
                    </div>

                    <div v-if="analysis.extracted.skills?.length">
                        <p class="text-xs font-medium text-slate-700">Extracted skills</p>
                        <div class="mt-1 flex flex-wrap gap-1.5">
                            <span v-for="s in analysis.extracted.skills" :key="s" class="rounded-full bg-slate-100 px-2 py-0.5 text-xs text-slate-700 ring-1 ring-inset ring-slate-200">
                                {{ s }}
                            </span>
                        </div>
                    </div>

                    <div v-if="analysis.extracted.job_titles?.length">
                        <p class="text-xs font-medium text-slate-700">Job titles</p>
                        <p class="mt-1 text-sm text-slate-600">{{ analysis.extracted.job_titles.join(', ') }}</p>
                    </div>

                    <div v-if="analysis.profile_gaps?.length">
                        <p class="text-xs font-medium text-slate-700">Profile gaps</p>
                        <ul class="mt-1 list-disc space-y-0.5 pl-5 text-xs text-slate-600">
                            <li v-for="(g, i) in analysis.profile_gaps" :key="i">{{ g }}</li>
                        </ul>
                    </div>

                    <div v-if="analysis.extracted.improvements?.length">
                        <p class="text-xs font-medium text-slate-700">Improvement suggestions</p>
                        <ul class="mt-1 list-disc space-y-0.5 pl-5 text-xs text-slate-600">
                            <li v-for="(imp, i) in analysis.extracted.improvements" :key="i">{{ imp }}</li>
                        </ul>
                    </div>

                    <div v-if="analysis.suggestions?.length">
                        <p class="text-xs font-medium text-slate-700">Apply suggestions</p>
                        <ul class="mt-2 space-y-1">
                            <li v-for="(s, i) in analysis.suggestions" :key="i" class="flex items-center gap-2 text-sm text-slate-700">
                                <input type="checkbox" :checked="approved.has(i)" @change="toggleApproved(i)" class="rounded border-slate-300 text-emerald-500 focus:ring-emerald-500" />
                                <span class="text-xs">{{ s.type }}: {{ s.value }}</span>
                            </li>
                        </ul>
                        <button
                            type="button"
                            class="mt-3 rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-slate-900 hover:bg-emerald-400"
                            @click="applyApproved"
                        >
                            Apply approved
                        </button>
                    </div>
                </div>
            </section>
        </template>
    </div>
</template>
