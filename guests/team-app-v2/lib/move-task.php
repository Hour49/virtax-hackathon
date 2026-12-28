<?php
declare(strict_types=1);

// Takes the form of move_button(). Somebody else's move in the meantime is never overwritten.
function move_task(Workspace $space, string $destination, array &$errors): void
{
    if ($_SERVER['REQUEST_METHOD'] !== 'POST') { return; }
    $body = ['id' => posted_id('task'), 'from' => posted('from'), 'state' => posted('state')];
    save_or_error(fn(): array => $space->api->save('tasks.move', $body), $destination, $errors);
}
