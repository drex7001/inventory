<?php

namespace App\Models\Inventory;

use App\Enums\Inventory\DriftReportStatus;
use Database\Factories\Inventory\InventoryDriftReportFactory;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;

class InventoryDriftReport extends Model
{
    /** @use HasFactory<InventoryDriftReportFactory> */
    use HasFactory;

    protected $guarded = [];

    protected function casts(): array
    {
        return [
            'status' => DriftReportStatus::class,
            'started_at' => 'immutable_datetime',
            'finished_at' => 'immutable_datetime',
            'metadata' => 'array',
        ];
    }

    public function tenant(): BelongsTo
    {
        return $this->belongsTo(Tenant::class);
    }

    public function snapshot(): BelongsTo
    {
        return $this->belongsTo(LegacyStockSnapshot::class, 'legacy_stock_snapshot_id');
    }

    public function lines(): HasMany
    {
        return $this->hasMany(InventoryDriftLine::class);
    }
}
