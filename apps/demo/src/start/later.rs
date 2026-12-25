//! While people use the demo, new versions need containers and others make room. The program that waits for Ctrl-C makes and
//! removes them itself, one after the other. So no call to Docker is ever left alone, and no two of them meet.

use super::{Demo, Ended};
use crate::containers::{Data, begin};
use crate::docker::{Image, Thing};
use crate::homes::{Home, Order, Wants};
use crate::product::Product;
use std::pin::pin;

pub(super) struct Later<'a, 'b> {
    demo: &'a mut Demo<'b>,
    image: Image,
    data: Data,
    /// `None`: the end has begun.
    product: Option<Product>,
    wants: Wants,
    /// They have to be gone before anything new is made.
    goes: Vec<Thing>,
}

/// Why there is no new container.
enum Not {
    Ended(Ended),
    /// It concerns only those who wait for it.
    Made(String),
}

impl From<Ended> for Not {
    fn from(ended: Ended) -> Self {
        Self::Ended(ended)
    }
}

impl<'a, 'b> Later<'a, 'b> {
    pub fn new(demo: &'a mut Demo<'b>, image: Image, product: Product, wants: Wants) -> Self {
        Self {
            demo,
            image,
            data: product.data.clone(),
            product: Some(product),
            wants,
            goes: vec![],
        }
    }

    /// Until somebody ends it.
    pub async fn lasts(mut self) -> Ended {
        loop {
            tokio::select! {
                biased;
                () = &mut self.demo.stop.0 => {
                    self.closes().await;
                    return Ended::Asked;
                }
                Some(trouble) = self.wants.troubles.recv() => self.demo.tells(&trouble),
                Some(order) = self.wants.orders.recv() => {
                    if let Err(ended) = self.makes(order).await {
                        return ended;
                    }
                }
            }
        }
    }

    async fn closes(&mut self) {
        if let Some(product) = self.product.take() {
            product.close().await;
        }
    }

    /// Waits for a call to Docker, and tells meanwhile what the pages have found. A stop ends the server first, so that
    /// nobody begins anything new, also no wish. Then Docker finishes what it began.
    async fn waits_for<T>(&mut self, call: impl Future<Output = T> + Send) -> Result<T, Ended> {
        let mut call = pin!(call);
        loop {
            tokio::select! {
                biased;
                () = &mut self.demo.stop.0 => break,
                done = &mut call => return Ok(done),
                Some(trouble) = self.wants.troubles.recv() => self.demo.tells(&trouble),
            }
        }
        self.closes().await;
        call.await;
        Err(Ended::Asked)
    }

    async fn makes(&mut self, order: Order) -> Result<(), Ended> {
        let made = match self.tries(&order).await {
            Ok(home) => Ok(home),
            Err(Not::Ended(ended)) => return Err(ended),
            Err(Not::Made(why)) => {
                self.demo.tells(&why);
                Err(why)
            }
        };
        order.answer(made);
        Ok(())
    }

    async fn tries(&mut self, order: &Order) -> Result<Home, Not> {
        let gone = order.instead_of.as_deref();
        self.goes.extend(gone.map(|name| self.demo.thing(name)));
        self.clears().await?;
        let docker = self.demo.docker.clone();
        let new = self
            .demo
            .begins(&order.name, &self.image, order.files.clone());
        let made = self.waits_for(begin(&*docker, new)).await?;
        let (container, line) = match made {
            Ok(made) => made,
            Err(why) => {
                // Something of it can be there. It is no use to anybody.
                self.goes.push(self.demo.thing(&order.name));
                match self.clears().await {
                    Err(Not::Made(why)) => self.demo.tells(&why),
                    done => done?,
                }
                return Err(Not::Made(why.to_string()));
            }
        };
        let line = self.data.serves(&container, line);
        Ok(Home::new(container, line))
    }

    /// Removes what has to go. Some of it never came to be, or went by itself, so Docker is asked first. `Err`: one of them
    /// can still be there, and is tried again before the next new one.
    async fn clears(&mut self) -> Result<(), Not> {
        if self.goes.is_empty() {
            return Ok(());
        }
        let docker = self.demo.docker.clone();
        let stays = |why| Not::Made(format!("an old container could not be removed: {why}"));
        let there = self.waits_for(docker.labelled()).await?;
        let there = there.map_err(stays)?;
        self.goes.retain(|thing| there.contains(thing));
        while let Some(thing) = self.goes.first().cloned() {
            let removed = self.waits_for(docker.remove(&thing)).await?;
            removed.map_err(stays)?;
            self.goes.retain(|one| *one != thing);
            self.demo.began.retain(|one| *one != thing);
        }
        Ok(())
    }
}
