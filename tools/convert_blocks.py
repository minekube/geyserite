#!/usr/bin/env python3
"""
Convert Java Blocks.java to Rust blocks.rs
Reads the Java file and generates Rust block definitions.
"""

import re
import sys

def convert_java_to_rust(java_content):
    """Convert Java block definitions to Rust"""

    # Extract block definitions
    pattern = r'public static final Block (\w+) = register\(([^;]+)\);'
    matches = re.findall(pattern, java_content, re.DOTALL)

    rust_blocks = []

    for block_name, block_def in matches:
        # Clean up the definition
        block_def = block_def.strip()

        # Convert to Rust format
        rust_def = block_def

        # Convert 'new Block(' to 'Block::with_builder('
        rust_def = re.sub(r'new Block\("([^"]+)",\s*builder\(\)', r'Block::with_builder("\1", BlockBuilder::new()', rust_def)

        # Convert block type constructors - use Block::with_builder for unported types
        rust_def = re.sub(r'new WaterBlock\("([^"]+)",\s*builder\(\)', r'WaterBlock::new("\1", BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new BannerBlock\("([^"]+)",\s*(\d+),\s*builder\(\)', r'BannerBlock::new("\1", \2, BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new BedBlock\("([^"]+)",\s*(\d+),\s*builder\(\)', r'BedBlock::new("\1", \2, BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new FlowerPotBlock\("([^"]+)",\s*([A-Z_]+),\s*builder\(\)', r'FlowerPotBlock::new("\1", &\2, BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new ChestBlock\("([^"]+)",\s*builder\(\)', r'ChestBlock::new("\1", BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new DoorBlock\("([^"]+)",\s*builder\(\)', r'DoorBlock::new("\1", BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new CauldronBlock\("([^"]+)",\s*builder\(\)', r'CauldronBlock::new("\1", BlockBuilder::new()', rust_def)
        # FurnaceBlock, LecternBlock, MovingPistonBlock not ported yet - use Block
        rust_def = re.sub(r'new FurnaceBlock\("([^"]+)",\s*builder\(\)', r'Block::with_builder("\1", BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new LecternBlock\("([^"]+)",\s*builder\(\)', r'Block::with_builder("\1", BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new MovingPistonBlock\("([^"]+)",\s*builder\(\)', r'Block::with_builder("\1", BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new SkullBlock\("([^"]+)",\s*([A-Z_]+),\s*builder\(\)', r'SkullBlock::new("\1", SkullType::\2, BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new WallSkullBlock\("([^"]+)",\s*([A-Z_]+),\s*builder\(\)', r'WallSkullBlock::new("\1", SkullType::\2, BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new ButtonBlock\("([^"]+)",\s*builder\(\)', r'ButtonBlock::new("\1", BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new TrapDoorBlock\("([^"]+)",\s*builder\(\)', r'TrapdoorBlock::new("\1", BlockBuilder::new()', rust_def)
        rust_def = re.sub(r'new PistonBlock\("([^"]+)",\s*builder\(\)', r'PistonBlock::new("\1", BlockBuilder::new()', rust_def)

        # Convert method calls to snake_case
        rust_def = rust_def.replace('.requiresCorrectToolForDrops()', '.requires_correct_tool_for_drops()')
        rust_def = rust_def.replace('.destroyTime(', '.destroy_time(')
        rust_def = rust_def.replace('.pushReaction(PistonBehavior.', '.push_reaction(PistonBehavior::')
        rust_def = rust_def.replace('.setBlockEntity(BlockEntityType.', '.set_block_entity(BlockEntityType::')
        rust_def = rust_def.replace('.booleanState(', '.boolean_state(')
        rust_def = rust_def.replace('.intState(', '.int_state(')
        rust_def = rust_def.replace('.enumState(', '.enum_state(')

        # Convert property constants FIRST
        for prop in ['SNOWY', 'LEVEL', 'WATERLOGGED', 'HANGING', 'STAGE', 'DUSTED', 'AGE_4',
                     'CRACKED', 'HORIZONTAL_FACING', 'CRAFTING', 'ORIENTATION', 'TRIGGERED',
                     'OMINOUS', 'TRIAL_SPAWNER_STATE', 'VAULT_STATE', 'BOTTOM', 'TIP',
                     'EAST_WALL', 'NORTH_WALL', 'SOUTH_WALL', 'WEST_WALL', 'AXIS']:
            rust_def = re.sub(r'\b' + prop + r'\b', f'properties::{prop}', rust_def)

        # Handle enum states with values
        rust_def = re.sub(r'Direction\.(\w+)', r'Direction::\1', rust_def)
        rust_def = re.sub(r'Axis\.VALUES', r'&Axis::VALUES', rust_def)
        rust_def = re.sub(r'FrontAndTop\.VALUES', r'&FrontAndTop::VALUES', rust_def)
        rust_def = re.sub(r'ChestType\.VALUES', r'&ChestType::VALUES', rust_def)

        # Close the builder call
        if not rust_def.endswith(')'):
            rust_def += ')'

        # Create pub const
        rust_line = f'// pub const {block_name}: Block = {rust_def};'
        rust_blocks.append(rust_line)

    return rust_blocks

def main():
    java_path = '/path/to/geyserite/upstream/GeyserMC/Geyser/core/src/main/java/org/geysermc/geyser/level/block/Blocks.java'

    with open(java_path, 'r') as f:
        java_content = f.read()

    rust_blocks = convert_java_to_rust(java_content)

    # Print Rust code
    print('//! Block registry')
    print('//!')
    print('//! Ported from: org/geysermc/geyser/level/block/Blocks.java')
    print('//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/Blocks.java')
    print('//!')
    print('//! NOTE: Block definitions are commented out for now as we need to set up proper')
    print('//! registry infrastructure. This file serves as a complete reference of all blocks.')
    print('//! Uncomment and integrate with registry system when ready.')
    print()
    print('use crate::level::block::types::{')
    print('    Block, BlockBuilder, WaterBlock, BannerBlock, BedBlock, FlowerPotBlock,')
    print('    ButtonBlock, TrapdoorBlock, PistonBlock, WallSkullBlock,')
    print('};')
    print('use crate::level::block::{ChestBlock, DoorBlock, CauldronBlock, SkullBlock, SkullType};')
    print('#[allow(unused_imports)]')
    print('use crate::level::block::property;')
    print('#[allow(unused_imports)]')
    print('use crate::level::physics::{Axis, Direction, PistonBehavior};')
    print('use geyserite_protocol_java::data::level::BlockEntityType;')
    print()
    print('// Total blocks: {}'.format(len(rust_blocks)))
    print()
    for block in rust_blocks:
        print(block)

if __name__ == '__main__':
    main()
