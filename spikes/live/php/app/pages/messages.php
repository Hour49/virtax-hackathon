<?php
return ['title' => 'Messages', 'body' => function (): string {
    $rows = [];
    foreach (data('/v1/messages') as $one) {
        $rows['message-' . $one['id']] = [$one['from'], $one['to'], $one['text']];
    }
    return table('All messages', ['From', 'To', 'Message'], $rows);
}];
