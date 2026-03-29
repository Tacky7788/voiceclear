use ringbuf::{
    traits::Split,
    HeapRb,
};

pub type RbProducer = ringbuf::wrap::caching::Caching<
    std::sync::Arc<ringbuf::SharedRb<ringbuf::storage::Heap<f32>>>,
    true,
    false,
>;
pub type RbConsumer = ringbuf::wrap::caching::Caching<
    std::sync::Arc<ringbuf::SharedRb<ringbuf::storage::Heap<f32>>>,
    false,
    true,
>;

#[allow(dead_code)]
pub struct RingBuffer {
    pub producer: RbProducer,
    pub consumer: RbConsumer,
}

#[allow(dead_code)]
impl RingBuffer {
    pub fn new(capacity: usize) -> Self {
        let rb = HeapRb::<f32>::new(capacity);
        let (producer, consumer) = rb.split();
        Self { producer, consumer }
    }
}

#[allow(dead_code)]
pub struct SharedRingBuffer {
    pub producer: RbProducer,
    pub consumer: RbConsumer,
}

pub fn make_ring_buffer(capacity: usize) -> (RbProducer, RbConsumer) {
    let rb = HeapRb::<f32>::new(capacity);
    rb.split()
}
