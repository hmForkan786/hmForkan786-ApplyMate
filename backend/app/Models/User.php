<?php

namespace App\Models;

// use Illuminate\Contracts\Auth\MustVerifyEmail;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Relations\BelongsToMany;
use Illuminate\Foundation\Auth\User as Authenticatable;
use Illuminate\Notifications\Notifiable;
use Illuminate\Support\Collection;
use Laravel\Sanctum\HasApiTokens;

class User extends Authenticatable
{
    /** @use HasFactory<\Database\Factories\UserFactory> */
    use HasApiTokens, HasFactory, Notifiable;

    /**
     * The attributes that are mass assignable.
     *
     * @var list<string>
     */
    protected $fillable = [
        'name',
        'email',
        'password',
    ];

    /** Authoritative role/permission data sent to the SPA on login and /me. */
    protected $appends = ['role_names', 'permission_names', 'is_super_admin'];

    public function getRoleNamesAttribute(): array
    {
        return $this->roleNames();
    }

    public function getPermissionNamesAttribute(): array
    {
        return $this->permissionNames();
    }

    public function getIsSuperAdminAttribute(): bool
    {
        return $this->isSuperAdmin();
    }

    /**
     * The attributes that should be hidden for serialization.
     *
     * @var list<string>
     */
    protected $hidden = [
        'password',
        'remember_token',
    ];

    /**
     * Get the attributes that should be cast.
     *
     * @return array<string, string>
     */
    protected function casts(): array
    {
        return [
            'email_verified_at' => 'datetime',
            'password' => 'hashed',
            'is_admin' => 'boolean',
            'suspended_at' => 'datetime',
        ];
    }

    public function isSuspended(): bool
    {
        return $this->suspended_at !== null;
    }

    public function roles(): BelongsToMany
    {
        return $this->belongsToMany(Role::class, 'role_user');
    }

    /** Effective permissions are the union of all assigned roles. */
    public function permissions(): Collection
    {
        return $this->roles->flatMap(fn (Role $role) => $role->permissions)->unique('id')->values();
    }

    public function roleNames(): array
    {
        return $this->roles->pluck('name')->all();
    }

    public function permissionNames(): array
    {
        return $this->permissions()->pluck('name')->all();
    }

    public function hasRole(string $role): bool
    {
        return $this->roles->contains('name', $role);
    }

    public function isSuperAdmin(): bool
    {
        return $this->roles->contains(fn (Role $role) => (bool) $role->is_super_admin);
    }

    public function hasPermission(string $permission): bool
    {
        if ($this->isSuperAdmin()) {
            return true;
        }

        // Backward compatibility for pre-RBAC admin accounts until an
        // administrator assigns explicit roles.
        if ((bool) $this->is_admin && $this->roles->isEmpty()) {
            return true;
        }

        return $this->permissions()->contains('name', $permission);
    }

    public function profile()
    {
        return $this->hasOne(Profile::class);
    }

    public function educations()
    {
        return $this->hasMany(Education::class);
    }

    public function experiences()
    {
        return $this->hasMany(Experience::class);
    }

    public function resumes()
    {
        return $this->hasMany(Resume::class);
    }

    public function savedJobs()
    {
        return $this->hasMany(SavedJob::class);
    }

    public function applications()
    {
        return $this->hasMany(Application::class);
    }

    public function jobSearchPreference()
    {
        return $this->hasOne(JobSearchPreference::class);
    }

    public function savedSearches()
    {
        return $this->hasMany(SavedSearch::class);
    }

    public function certifications()
    {
        return $this->hasMany(Certification::class);
    }

    public function projects()
    {
        return $this->hasMany(Project::class);
    }

    public function languages()
    {
        return $this->hasMany(Language::class);
    }

    public function jobAnalyses()
    {
        return $this->hasMany(JobAnalysis::class);
    }

    public function jobProfileAssessments()
    {
        return $this->hasMany(JobProfileAssessment::class);
    }
}
