<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;

class JobSource extends Model
{
    use HasFactory;

    protected $fillable = ['name', 'type', 'base_url'];

    public function jobListings(): HasMany
    {
        return $this->hasMany(JobListing::class);
    }
}
