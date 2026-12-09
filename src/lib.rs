use std::time::{Duration, Instant};

pub struct Data {
    pub value: String,
    pub ex: u64,
    pub px: u64,
    start: Instant,
    end: Instant,
}

impl Data {
    pub fn new(value: String, ex: u64, px: u64) -> Data {
        Data {
            value: value,
            ex: ex,
            px: px,
            start: Instant::now(),
            end: Instant::now(),
        }
    }
    pub fn init_timer(&mut self) {
        self.set_start();
    }

    pub fn check_timer(&mut self) {
        //eprintln!("struct ex={} px={}", self.ex, self.px);
        if (self.ex == 0 && self.px == 0) {
            return;
        }

        if Instant::now() > self.end {
            self.value = "$-1\r\n".to_string();
        }
    }

    fn set_start(&mut self) {
        self.start = Instant::now();
        // when func will end
        self.set_expire();
    }

    fn set_expire(&mut self) {
        if self.ex != 0 {
            self.end = self.start + Duration::from_secs(self.ex);
        }

        if self.px != 0 {
            self.end = self.start + Duration::from_millis(self.px);
        }

        eprintln!("struct ex={} px={}", self.ex, self.px)
    }
}
pub struct ListTable {
    lists: Vec<List>,
}

impl ListTable {
    pub fn new() -> ListTable {
        ListTable { lists: Vec::new() }
    }
    pub fn list_exist(&mut self, name: String) -> bool {
        return self.lists.iter().any(|list| list.name == name);
    }
}

pub struct List {
    pub name: String,
    pub elements: Vec<String>,
}

impl List {
    pub fn new() -> List {
        List {
            name: "".to_string(),
            elements: Vec::new(),
        }
    }

    // change list name
    pub fn update_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    // add element to list
    pub fn add_to_back(&mut self, content: String) {
        self.elements.push(content)
    }

    // insert to front
    pub fn add_to_front(&mut self, content: String) {
        self.elements.insert(0, content);
    }

    pub fn get_list_len(&mut self) -> usize {
        //eprintln!("list content = {:?}, lst_len={}", self.elements, self.elements.len());
        return self.elements.len();
    }

    // pop left most key
    pub fn remove_first_val(&mut self) -> String {
        if self.get_list_len() > 0 {
            return self.elements.remove(0)
        }

        return "".to_string()
    }

     pub fn remove_mult_val(&mut self, idx: usize) -> Vec<String> {
        
        if idx == 0 {
            let val = self.remove_first_val();
            return vec![val]
        }

        if self.get_list_len() > idx {
            let res = self.elements.drain(0.. idx).collect();
            return res;
        }

        return Vec::new()
    }

    pub fn get_range(&mut self, start: usize, end: usize) -> Vec<String> {
        // start must < end and within range, positive index only now
        let lst_len = self.get_list_len();
        if start < end {
            if end <= self.elements.len() - 1 {
                return self.elements[start..end + 1].to_vec();
            } else {
                // return last element
                return self.elements[start..lst_len].to_vec();
            }
        }

        return Vec::new();
    }

    // display after an element is added to list
    pub fn display(&mut self) -> String {
        return format!("(integer) {}", self.elements.len());
    }
}
