<?php

namespace App\Enums\Inventory;

enum SnapshotStatus: string
{
    case Pending = 'pending';
    case Imported = 'imported';
    case Failed = 'failed';
}
