<?php
declare(strict_types=1);
$requireLibrary('task-view');

$handler = static function (Workspace $space): string
{
    $id = query_id('id');
    $task = $space->task($id);
    $address = '/task?id=' . $id;
    $works = $space->may_work($task['team']);
    $workers = ['' => 'Nobody yet'] + $space->workers($task['team']);
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        $save = posted('save');
        if ($save === 'move') {
            check_choice($errors, 'state', 'State', TASK_STATES);
            $body = ['id' => $id, 'from' => posted('from'), 'state' => posted('state')];
            save_or_error(fn(): array => $space->api->save('tasks.move', $body), $address, $errors);
        } elseif ($save === 'assign') {
            check_choice($errors, 'assignee', 'Who does it', $workers);
            $body = ['id' => $id, 'from' => posted('from') ?: null, 'assignee' => posted('assignee') ?: null];
            save_or_error(fn(): array => $space->api->save('tasks.assign', $body), $address, $errors);
        } elseif ($save === 'waiting') {
            $value = ['waiting' => posted('waiting') === '1'];
            save_or_error(fn(): array => $space->api->saveExtra('d4b1', 'task-' . $id, $value), $address, $errors);
        } else {
            check_text($errors, 'text', 'Your comment', 4000);
            save_or_error(fn(): array => $space->api->save('comments.create', ['task' => $id, 'text' => posted('text')]), $address, $errors);
        }
        $task = $space->task($id);
    }
    $comments = $space->api->items('comments.list', ['task' => $id]);
    $project = $space->project($task['project']);
    $saved = $space->api->extra('d4b1', 'task-' . $id);
    $waiting = posted('save') === 'waiting' ? posted('waiting') === '1' : ($saved['value']['waiting'] ?? false) === true;

    errors($errors);
    ?>
    <p class="above">
        <a href="/board?project=<?= h($project['id']) ?>"><?= h($project['name']) ?></a>
    </p>
    <h1><?= h($task['title']) ?></h1>
    <article class="columns task" id="task-<?= h($id) ?>">
        <div>
            <p class="facts"><?= state_label($task['state']) . priority_label($task['priority']) . due_label($task, $space->now) ?></p>
            <?php if ($task['details'] !== ''): ?>
            <p class="prose details"><?= h($task['details']) ?></p>
            <?php endif; ?>
            <section class="section" id="comments">
                <h2>Comments</h2>
                <?php if (!$comments): ?>
                <p class="muted">Nobody has written anything yet.</p>
                <?php endif; ?>
                <ol class="comments">
                    <?php foreach ($comments as $comment): ?>
                    <li id="comment-<?= h($comment['id']) ?>">
                        <?= avatar($comment['author'], $space->name($comment['author'])) ?>
                        <div>
                            <p class="comment-head">
                                <strong><?= h($space->name($comment['author'])) ?></strong>
                                <time datetime="<?= h($comment['created_at']) ?>"><?= h(when($comment['created_at'])) ?></time>
                            </p>
                            <p class="prose"><?= h($comment['text']) ?></p>
                        </div>
                    </li>
                    <?php endforeach; ?>
                </ol>
                <?php form_start($address); ?>
                    <?php hidden('save', 'comment'); ?>
                    <?php field('text', 'Your comment', $errors, 'textarea', 4000); ?>
                    <button type="submit">Send comment</button>
                </form>
            </section>
        </div>
        <aside class="panel">
            <?php if ($works): ?>
            <?php form_start($address, 'inline'); ?>
                <?php hidden('save', 'move'); ?>
                <?php hidden('from', $task['state']); ?>
                <?php choices('state', 'State', TASK_STATES, $errors, $task['state']); ?>
                <button class="quiet" type="submit">Save state</button>
            </form>
            <?php form_start($address, 'inline'); ?>
                <?php hidden('save', 'assign'); ?>
                <?php hidden('from', (string) $task['assignee']); ?>
                <?php choices('assignee', 'Who does it', $workers, $errors, (string) $task['assignee']); ?>
                <button class="quiet" type="submit">Save person</button>
            </form>
            <?php endif; ?>
            <?php form_start($address, 'inline'); ?>
                <?php hidden('save', 'waiting'); ?>
                <div class="field">
                    <label class="tick"><input type="checkbox" name="waiting" value="1"<?= $waiting ? ' checked' : '' ?>>I am waiting for this</label>
                </div>
                <button class="quiet" type="submit">Save tick</button>
            </form>
            <dl>
                <?php if (!$works): ?>
                <dt>Who does it</dt>
                <dd><?= h($space->name($task['assignee'])) ?></dd>
                <?php endif; ?>
                <dt>Due</dt>
                <dd><?= h($task['due'] === null ? 'No date' : day($task['due'], $space->now)) ?></dd>
                <dt>Team</dt>
                <dd><?= h($space->team($task['team'])['name']) ?></dd>
                <dt>Added</dt>
                <dd><?= h($space->name($task['created_by']) . ', ' . when($task['created_at'])) ?></dd>
                <dt>Last change</dt>
                <dd><?= h($space->name($task['changed_by']) . ', ' . when($task['changed_at'])) ?></dd>
            </dl>
        </aside>
    </article>
    <?php
    return $task['title'];
};
return ['menu' => null, 'roles' => ['admin', 'member', 'guest'], 'order' => 22, 'handler' => $handler];
