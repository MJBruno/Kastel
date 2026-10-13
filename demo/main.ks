async func churn(n) -> int {
    let i = 0;
    let keep = [];
    while i < n {
        let tmp = [i, i + 1, i + 2];
        if i % 100 == 0 {
            keep.add(tmp);
        }
        i = i + 1;
        if i % 50 == 0 {
            yield();
        }
    }
    return keep.size();
}

func main_work() -> int {
    let local = [10, 20, 30];
    let t = churn(20000);
    let r = await t;
    return local[0] + local[1] + local[2] + r;
}

let result = main_work();
