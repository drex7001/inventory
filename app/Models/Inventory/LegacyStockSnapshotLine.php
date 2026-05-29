<?php

namespace App\Models\Inventory;

use App\Enums\Inventory\SnapshotLineStatus;
use Database\Factories\Inventory\LegacyStockSnapshotLineFactory;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

class LegacyStockSnapshotLine extends Model
{
    /** @use HasFactory<LegacyStockSnapshotLineFactory> */
    use HasFactory;

    protected $guarded = [];

    protected function casts(): array
    {
        return [
            'status' => SnapshotLineStatus::class,
            'metadata' => 'array',
        ];
    }

    public function snapshot(): BelongsTo
    {
        return $this->belongsTo(LegacyStockSnapshot::class, 'legacy_stock_snapshot_id');
    }

    public function tenant(): BelongsTo
    {
        return $this->belongsTo(Tenant::class);
    }

    public function sku(): BelongsTo
    {
        return $this->belongsTo(Sku::class);
    }

    public function location(): BelongsTo
    {
        return $this->belongsTo(Location::class);
    }
}
