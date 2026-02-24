# test_group_axioms.py

import torch
from ifa_group import group_elements, cayley_table, group_add, element_to_index

def test_closure():
    for i, a in enumerate(group_elements):
        for j, b in enumerate(group_elements):
            c = group_add(a,b)
            assert tuple(c.flatten().tolist()) in element_to_index

def test_identity():
    identity = group_elements[0]
    for i, g in enumerate(group_elements):
        assert torch.equal(group_add(g, identity), g)

def test_self_inverse():
    identity = group_elements[0]
    for g in group_elements:
        assert torch.equal(group_add(g, g), identity)

def test_commutativity():
    for i,a in enumerate(group_elements):
        for j,b in enumerate(group_elements):
            ab = group_add(a,b)
            ba = group_add(b,a)
            assert torch.equal(ab, ba)

def test_cayley_matches():
    for i,a in enumerate(group_elements):
        for j,b in enumerate(group_elements):
            idx = cayley_table[i,j].item()
            c = group_add(a,b)
            expected = element_to_index[tuple(c.flatten().tolist())]
            assert idx == expected

if __name__ == "__main__":
    test_closure()
    test_identity()
    test_self_inverse()
    test_commutativity()
    test_cayley_matches()
    print("All group tests passed!")
# test_group_axioms.py

import torch
from ifa_group import group_elements, cayley_table, group_add, element_to_index

def test_closure():
    for i, a in enumerate(group_elements):
        for j, b in enumerate(group_elements):
            c = group_add(a,b)
            assert tuple(c.flatten().tolist()) in element_to_index

def test_identity():
    identity = group_elements[0]
    for i, g in enumerate(group_elements):
        assert torch.equal(group_add(g, identity), g)

def test_self_inverse():
    identity = group_elements[0]
    for g in group_elements:
        assert torch.equal(group_add(g, g), identity)

def test_commutativity():
    for i,a in enumerate(group_elements):
        for j,b in enumerate(group_elements):
            ab = group_add(a,b)
            ba = group_add(b,a)
            assert torch.equal(ab, ba)

def test_cayley_matches():
    for i,a in enumerate(group_elements):
        for j,b in enumerate(group_elements):
            idx = cayley_table[i,j].item()
            c = group_add(a,b)
            expected = element_to_index[tuple(c.flatten().tolist())]
            assert idx == expected

if __name__ == "__main__":
    test_closure()
    test_identity()
    test_self_inverse()
    test_commutativity()
    test_cayley_matches()
    print("All group tests passed!")
