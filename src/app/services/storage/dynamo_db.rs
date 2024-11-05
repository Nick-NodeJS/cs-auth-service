use aws_sdk_dynamodb::{Client, Error};
use aws_config::{meta::region::RegionProviderChain, BehaviorVersion};
use aws_sdk_dynamodb::model::AttributeValue;
use std::collections::HashMap;

pub struct DynamoDbService {
    client: Client,
}

impl DynamoDbService {
    // Function to initialize the DynamoDbService
    pub async fn new() -> Result<Self, Error> {
        // Automatically loads the region and credentials from environment or config files
        let region_provider = RegionProviderChain::default_provider().or_else("us-west-2");
        let config = aws_config::defaults(BehaviorVersion::v2024_03_28()).region(region_provider).load().await;
        let client = Client::new(&config);

        Ok(DynamoDbService { client })
    }

    // Get an item from a DynamoDB table
    pub async fn get_item(&self, table_name: &str, key: &str, key_value: &str) -> Result<Option<String>, Error> {
        let request = self.client.get_item()
            .table_name(table_name)
            .key(key, aws_sdk_dynamodb::model::AttributeValue::S(key_value.to_string()));

        let result = request.send().await?;
        if let Some(item) = result.item {
            Ok(Some(format!("{:?}", item)))
        } else {
            Ok(None)
        }
    }

    // Insert an item to a DynamoDB table
    pub async fn insert_item(
        &self,
        table_name: &str,
        key: &str,
        key_value: &str,
        attributes: HashMap<String, AttributeValue>,
    ) -> Result<(), Error> {
        // Construct the item to be inserted with the primary key
        let mut item = attributes;
        item.insert(key.to_string(), AttributeValue::S(key_value.to_string()));

        // Send the put_item request to DynamoDB
        self.client
            .put_item()
            .table_name(table_name)
            .set_item(Some(item))
            .send()
            .await?;

        Ok(())
    }
}