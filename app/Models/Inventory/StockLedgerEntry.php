<?php

namespace App\Models\Inventory;

use App\Enums\Inventory\MovementType;
use Database\Factories\Inventory\StockLedgerEntryFactory;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use RuntimeException;

class StockLedgerEntry extends Model
{
    /** @use HasFactory<StockLedgerEntryFactory> */
    use HasFactory;

    protected $guarded = [];

    protected function casts(): array
    {
        return [
            'movement_type' => MovementType::class,
            'occurred_at' => 'immutable_datetime',
            'metadata' => 'array',
        ];
    }

    protected static function booted(): void
    {
        static::updating(fn (): never => throw new RuntimeException('Stock ledger entries are immutable.'));
        static::deleting(fn (): never => throw new RuntimeException('Stock ledger entries are immutable.'));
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

    public function actor(): BelongsTo
    {
        return $this->belongsTo(InventoryActor::class, 'actor_id');
    }
}
