gpui: Keep `PriorityQueueReceiver::try_iter()` exhausted after it sees an
empty queue so later items remain available to other receivers.
