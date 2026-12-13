<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

class SourceDiscoveryResult extends Model
{
    protected $fillable = ['user_id', 'website_name', 'url', 'description', 'source_category',
        'country_region', 'search_query', 'discovered_at', 'evidence_urls', 'verification_status',
        'confidence_score', 'confidence_basis', 'decision'];

    protected function casts(): array
    {
        return ['discovered_at' => 'datetime', 'evidence_urls' => 'array'];
    }
}
