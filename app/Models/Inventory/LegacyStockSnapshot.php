<?php

namespace App\Models\Inventory;

use App\Enums\Inventory\SnapshotStatus;
use Database\Factories\Inventory\LegacyStockSnapshotFactory;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;

class LegacyStockSnapshot extends Model
{
    /** @use HasFactory<LegacyStockSnapshotFactory> */
    use HasFactory;

    protected $guarded = [];

    protected function casts(): array
    {
        return [
            'status' => SnapshotStatus::class,
            'imported_at' => 'immutable_datetime',
            'metadata' => 'array',
        ];
    }

    public function tenant(): BelongsTo
    {
        return $this->belongsTo(Tenant::class);
    }

    public function lines(): HasMany
    {
        return $this->hasMany(LegacyStockSnapshotLine::class);
    }

    public function driftReports(): HasMany
    {
        return $this->hasMany(InventoryDriftReport::class);
    }
}
